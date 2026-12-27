import asyncio
import io
import json
import re

import pytest

from greta_client import Director, GretaClient, best, fastest, someone_else

FEEDBACK = "/topic/greta.output.feedback.BML"


class Core:
    """The connection to a greta-core that says each sentence in `seconds`. What all of them say goes to `said`."""
    seconds = 0.02

    def __init__(self, name, said):
        self.name, self.said = name, said
        self.texts, self.ready, self.line = {}, set(), []
        self.client = GretaClient()
        self.client._conn = self
        self.client._loop = asyncio.get_running_loop()

    def send(self, destination, body, headers):
        kind, rid = destination.rsplit(".", 1)[-1], headers["content-id"]
        if kind == "propose":
            self.texts[rid] = re.search(r">([^<]+)<", body.decode())[1]
            later(0.001, self.make, rid)
        elif kind == "play":
            self.line.append(rid)
            self.go_on()
        elif kind == "revoke" and self.line[:1] != [rid]:
            if rid in self.line:
                self.line.remove(rid)
            self.tell(rid, "revoked")
        elif kind == "cancel":
            # As the real one does, it takes away everything.
            self.line.remove(rid)
            self.tell(rid, "stopped")
            for other in {*self.line, *self.ready}:
                self.tell(other, "revoked")
            self.line, self.ready = [], set()

    def make(self, rid):
        if self.texts[rid] == "impossible":
            self.tell(rid, "dead")
        else:
            self.ready.add(rid)
            self.tell(rid, "ready")
            self.go_on()

    def go_on(self):
        if self.line and self.line[0] in self.ready:
            self.ready.remove(self.line[0])
            self.said.append(f"{self.name}: {self.texts[self.line[0]]}")
            self.tell(self.line[0], "start")
            later(self.seconds, self.end, self.line[0])

    def end(self, rid):
        if self.line[:1] == [rid]:
            self.line.pop(0)
            self.said.append(f"{self.name}.")
            self.tell(rid, "end")
            self.go_on()

    def tell(self, rid, kind):
        headers = {"destination": FEEDBACK, "feedback-id": rid, "feedback-type": kind, "feedback-time": "1000"}
        later(0, self.client._handle, headers, b"")


def later(seconds, what, *args):
    asyncio.get_running_loop().call_later(seconds, what, *args)


def writer(*sentences, after=0.0, every=0.0):
    async def write(prompt):
        await asyncio.sleep(after)
        for text in sentences:
            yield f"<fml-apml><speech>{text.format(prompt)}</speech></fml-apml>"
            await asyncio.sleep(every)
    return write


def scene(*names, **options):
    said = []
    cores = {name: Core(name, said) for name in names}
    return Director({name: core.client for name, core in cores.items()}, **options), cores, said


async def over(turn):
    await asyncio.wait_for(turn.over(), 5)
    return turn


async def test_the_preferred_answer_is_said_and_nobody_hears_the_others():
    director, _, said = scene("a")
    director.add_writer("model", writer("Yes, {}.", "Go on.", after=0.05))
    director.add_writer("script", writer("I see.", "Tell me more."))
    turn = await director.answer("sir")
    assert turn.said.writer == "model"
    await over(turn)
    assert said == ["a: Yes, sir.", "a.", "a: Go on.", "a."]
    assert [unit.state for unit in turn.candidates[1].units] == ["revoked", "revoked"]


async def test_another_answer_stands_in_when_the_preferred_one_is_late():
    director, _, said = scene("a", patience=0.05)
    director.add_writer("model", writer("Too late.", after=5))
    director.add_writer("script", writer("I see."))
    await over(await director.answer(""))
    assert said == ["a: I see.", "a."]


async def test_the_first_answer_is_waited_for_when_all_are_late():
    director, _, said = scene("a", patience=0.01)
    director.add_writer("model", writer("At last.", after=0.05))
    await over(await director.answer(""))
    assert said == ["a: At last.", "a."]


async def fails(prompt):
    raise RuntimeError("no service")
    yield


async def test_another_answer_stands_in_when_one_fails():
    director, _, said = scene("a")
    director.add_writer("model", fails)
    director.add_writer("bad voice", writer("impossible"))
    director.add_writer("script", writer("I see."))
    await over(await director.answer(""))
    assert said == ["a: I see.", "a."]


async def test_the_next_turn_goes_on_after_one_without_an_answer():
    director, _, said = scene("a")
    director.add_writer("model", fails)
    director.add_writer("script", writer("I see."))
    await director.answer("", ["script"])
    nothing = await over(await director.answer("", ["model"]))
    assert nothing.said is None and nothing.heard == [] and nothing.last_speaker == "a"
    await over(await director.answer("", ["script"]))
    assert said == ["a: I see.", "a."] * 2


async def test_the_fastest_answer_is_said():
    director, _, said = scene("a", rule=fastest)
    director.add_writer("model", writer("Slow.", after=5))
    director.add_writer("script", writer("Fast."))
    await over(await director.answer(""))
    assert said == ["a: Fast.", "a."]


async def test_the_best_answer_is_said_once_all_are_written():
    async def length(candidate, turn):
        await asyncio.sleep(0.001)
        return sum(len(unit.fml) for unit in candidate.units)

    director, _, said = scene("a", rule=best(length))
    director.add_writer("short", writer("Yes."))
    director.add_writer("long", writer("Yes.", "Tell me more.", every=0.01))
    director.add_writer("middle", writer("Yes, please."))
    await over(await director.answer(""))
    assert said == ["a: Yes.", "a.", "a: Tell me more.", "a."]


async def test_characters_take_turns_and_never_speak_at_once():
    director, _, said = scene("a", "b", rule=someone_else(fastest))
    for name in "ab":
        director.add_writer(name, writer(name + "{}", "and more"), agent=name)
    for number in range(4):
        turn = await director.answer(number)
        await turn.written()
    await over(turn)
    assert said == [line for n, name in enumerate("abab")
                    for line in (f"{name}: {name}{n}", f"{name}.", f"{name}: and more", f"{name}.")]


async def test_a_turn_waits_for_the_sentences_that_the_one_before_still_gets():
    director, _, said = scene("a")
    director.add_writer("long", writer("one", "two", every=0.05))
    director.add_writer("short", writer("three"))
    await director.answer("", ["long"])
    await over(await director.answer("", ["short"]))
    assert said == ["a: one", "a.", "a: two", "a.", "a: three", "a."]


async def test_a_turn_that_is_stopped_leaves_out_what_has_not_begun():
    for now, end in ((False, "a."), (True, None)):
        director, cores, said = scene("a")
        # Time enough to stop it, also on a busy computer.
        cores["a"].seconds = 0.5
        director.add_writer("model", writer("one", "two", "three"))
        director.add_writer("other", writer("four"))
        turn = await director.answer("", ["model"])
        await director._until(lambda: turn.heard)
        await turn.stop(now)
        await over(turn)
        assert [cores["a"].texts[unit.id] for unit in turn.heard] == ["one"]
        assert [unit.state for unit in turn.said.units] == ["stopped" if now else "end", "revoked", "revoked"]
        await over(await director.answer("", ["other"]))
        assert said == [line for line in ("a: one", end, "a: four", "a.") if line]


async def test_a_cut_takes_back_what_was_made_ahead_for_the_same_character():
    director, cores, said = scene("a", "b")
    for core in cores.values():
        core.seconds = 0.5
    for name in "ab":
        director.add_writer(name, writer(f"{name}{{}}"), agent=name)
    first = await director.answer(1, ["a"])
    second = await director.answer(2, ["a"])
    third = await director.answer(3, ["b"])
    await director._until(lambda: first.heard)
    await first.stop(now=True)
    await over(second)
    assert second.heard == [] and second.said.units[0].state == "revoked"
    await over(third)
    assert said == ["a: a1", "b: b3", "b."]


async def test_nobody_speaks_too_early_when_a_turn_between_is_stopped():
    director, cores, said = scene("a", "b", "c")
    cores["a"].seconds = 0.3
    for name in "abc":
        director.add_writer(name, writer(name), agent=name)
    await director.answer("", ["a"])
    second = await director.answer("", ["b"])
    await second.stop()
    third = await director.answer("", ["c"])
    # Nobody has heard b.
    assert second.ended and third.last_speaker == "a"
    await over(third)
    assert said == ["a: a", "a.", "c: c", "c."]


async def test_turns_keep_their_order_when_one_is_given_up_while_the_first_is_picked():
    director, _, said = scene("a", "b")
    director.add_writer("slow", writer("first", after=0.1), agent="a")
    director.add_writer("fast", writer("last"), agent="b")
    first = asyncio.create_task(director.answer("", ["slow"]))
    await asyncio.sleep(0)
    given_up = asyncio.create_task(director.answer("", ["fast"]))
    await asyncio.sleep(0)
    given_up.cancel()
    await over(await director.answer("", ["fast"]))
    await over(await first)
    assert said == ["a: first", "a.", "b: last", "b."]


async def test_the_others_go_on_when_one_character_is_lost():
    director, cores, said = scene("a", "b")
    cores["a"].seconds = 0.3
    for name in "ab":
        director.add_writer(name, writer(name), agent=name)
    await director.answer("", ["a"])
    lost = await director.answer("", ["b"])
    cores["b"].client._on_disconnected()
    cores["b"].send = None  # not callable, as good as a connection that raises
    third = await director.answer("", ["a"])
    await over(lost)
    await over(third)
    nobody = await over(await director.answer("", ["b"]))
    assert nobody.said is None
    assert said == ["a: a", "a."] * 2


async def test_an_answer_can_be_given_up_before_it_is_picked():
    director, _, said = scene("a")
    director.add_writer("model", writer("one", after=0.5))
    asked = asyncio.create_task(director.answer(""))
    await asyncio.sleep(0.01)
    await director.turns[0].stop()
    assert (await asyncio.wait_for(asked, 5)).said is None
    with pytest.raises(TimeoutError):
        await asyncio.wait_for(director.answer(""), 0.01)
    await asyncio.sleep(0.6)
    assert said == [] and director.turns[1].ended


async def test_a_rule_that_fails_leaves_nothing_behind():
    def broken(candidates, turn):
        return 1 / 0 if candidates[0].ready else None

    director, _, said = scene("a", rule=broken)
    director.add_writer("model", writer("one"))
    with pytest.raises(ZeroDivisionError):
        await director.answer("")
    await asyncio.sleep(0.05)
    assert said == [] and director.turns[0].candidates[0].units[0].state == "revoked"


async def test_a_turn_is_over_when_the_connection_is_lost():
    director, cores, _ = scene("a")
    cores["a"].seconds = 0.5
    director.add_writer("model", writer("one", "two"))
    turn = await director.answer("")
    await director._until(lambda: turn.heard)
    cores["a"].client._on_disconnected()
    await over(turn)
    assert [unit.state for unit in turn.said.units] == ["stopped", "dead"]


async def test_the_log_has_what_was_planned_dropped_and_heard():
    log = io.StringIO()
    director, _, _ = scene("a", "b", log=log)
    director.add_writer("model", writer("Yes."), agent="a")
    director.add_writer("other", writer("Non, été."), agent="b")
    turn = await over(await director.answer("Is it so?"))
    lines = [json.loads(line) for line in log.getvalue().splitlines()]
    assert all(line.pop("time") > 0 for line in lines)
    assert lines[0] == {"event": "prompt", "turn": 1, "prompt": "Is it so?"}
    planned = {line["writer"]: line for line in lines if line["event"] == "proposed"}
    assert "été" in planned["other"]["fml"] and planned["other"]["agent"] == "b"
    picked = next(line for line in lines if line["event"] == "picked")
    assert (picked["writer"], picked["agent"], picked["by"]) == ("model", "a", "rule") and picked["after"] >= 0
    became = {writer: [line["event"] for line in lines if line.get("unit") == planned[writer]["unit"]] for writer in planned}
    assert became == {"model": ["proposed", "ready", "start", "end"], "other": ["proposed", "ready", "revoked"]}
    assert turn.heard[0].id == planned["model"]["unit"]


def test_a_writer_needs_an_agent_when_there_are_several():
    director = Director({"a": GretaClient(), "b": GretaClient()})
    with pytest.raises(ValueError):
        director.add_writer("model", writer("one"))
    with pytest.raises(ValueError):
        director.add_writer("model", writer("one"), agent="c")
