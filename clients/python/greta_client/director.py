"""A director: has several answers made ahead, and says one of them.

A writer is a text generator that answers for one character. The sentences of all writers are made ahead, as units of greta-core.
A rule picks one answer: that one is said, and nobody notices the others. With several characters, picking an answer is also picking
who speaks. They take turns: one begins when the one before has ended.
"""
from __future__ import annotations

import asyncio
import inspect
import json
import logging
import time
from collections.abc import AsyncIterator, Awaitable, Callable, Iterable
from dataclasses import dataclass, field
from typing import Any, TextIO

from .client import GretaClient
from .messages import SpeechEvent

log = logging.getLogger("greta_client")

ENDS = ("end", "stopped", "dead", "revoked")


@dataclass(eq=False)
class Unit:
    """A sentence, as FML, and what became of it."""
    fml: str
    id: str
    state: str = "proposed"  # then the type of its last event: "ready", "start", and one of ENDS

    @property
    def heard(self) -> bool:
        """Whether it was said, or at least begun."""
        return self.state in ("start", "end", "stopped")


@dataclass(eq=False)
class Candidate:
    """The answer of one writer, as far as it is written."""
    writer: str
    agent: str
    units: list[Unit] = field(default_factory=list)
    whole: bool = False  # nothing is added any more

    @property
    def ready(self) -> bool:
        """Whether it can begin at once: its first sentence is made."""
        return bool(self.units) and self.units[0].state == "ready"

    @property
    def failed(self) -> bool:
        """Whether there is nothing to say: no sentence, or a first one that cannot be made, or was taken back."""
        return self.units[0].state in ENDS if self.units else self.whole


# Its argument is what the writers answer to; it yields FML, one sentence at a time.
Writer = Callable[[Any], AsyncIterator[str]]
# Gets the answers that have not failed, in the order of the writers, and the turn. It is asked again each time that something of them
# changes, until it returns one of them. None: it is too early to say.
Rule = Callable[[list[Candidate], "Turn"], "Candidate | None | Awaitable[Candidate | None]"]


def preferred(candidates: list[Candidate], turn: Turn) -> Candidate | None:
    """The first writer, once it is ready. The others stand in when it fails, or takes longer than the director's patience."""
    return candidates[0] if candidates[0].ready else None


def fastest(candidates: list[Candidate], turn: Turn) -> Candidate | None:
    """Whichever is ready first."""
    return next((c for c in candidates if c.ready), None)


def best(score: Callable[[Candidate, Turn], Any]) -> Rule:
    """The one with the highest score, once all are written. `score` may be async, to ask a model."""
    async def rule(candidates: list[Candidate], turn: Turn) -> Candidate | None:
        if not all(c.whole for c in candidates):
            return None
        scores = await asyncio.gather(*(_result(score(c, turn)) for c in candidates))
        return candidates[scores.index(max(scores))]
    return rule


def someone_else(rule: Rule) -> Rule:
    """Nobody speaks twice in a row, unless no other character has an answer. `rule` picks among the others."""
    def others(candidates: list[Candidate], turn: Turn) -> Any:
        last = turn.last_speaker
        return rule([c for c in candidates if c.agent != last] or candidates, turn)
    return others


class Turn:
    """One answer: what was written for it, which one was picked, and what was heard of it."""

    def __init__(self, director: Director, number: int, prompt: Any, candidates: list[Candidate]):
        self.number = number
        self.prompt = prompt
        self.candidates = candidates
        self.said: Candidate | None = None
        self.picked = False  # also when there is no answer to say
        self.stopped = False
        self._played = False  # each of its sentences has its place
        self._director = director
        self._tasks: dict[Candidate, asyncio.Task] = {}

    @property
    def last_speaker(self) -> str | None:
        """Who spoke before this turn, or is about to."""
        for turn in reversed(self._director.turns[:self.number - 1]):
            if turn.said and (turn.heard or not turn.stopped):
                return turn.said.agent
        return None

    @property
    def heard(self) -> list[Unit]:
        """The sentences that were said, or at least begun. It may still grow until the turn is over."""
        return [unit for unit in self.said.units if unit.heard] if self.said else []

    @property
    def ended(self) -> bool:
        if self.said is None:
            return self.picked
        return self._played and all(unit.state in ENDS for unit in self.said.units)

    async def written(self) -> None:
        """Waits until the answer that is said is written to its end: what comes next can be made while it is said."""
        await self._director._until(lambda: self.picked and (self.said is None or self.said.whole))

    async def over(self) -> None:
        """Waits until nothing of it is said any more."""
        await self._director._until(lambda: self.ended)

    async def stop(self, now: bool = False) -> None:
        """Leaves out the sentences that have not begun. The one that has goes on to its end, or is cut with `now`: that takes
        back everything that was made ahead for the same character, also for later turns."""
        self.stopped = True
        for candidate in self.candidates:
            await self._director._drop(self, candidate)
        for unit in self.heard if now else []:
            if unit.state == "start":
                await self._director.agents[self.said.agent].stop(unit.id)
        self._director._ring()


class Director:
    """`agents`: a connected client for each character, by name. `rule` picks who says what. After `patience` seconds without its
    decision, the first answer that is ready is said. `pause`: how long a character waits after another one has ended, in seconds.
    `log`: an open text file that gets a line of JSON for each thing that happens, with all texts."""

    def __init__(self, agents: dict[str, GretaClient], rule: Rule = preferred, patience: float = 2.0, pause: float = 0.0,
                 log: TextIO | None = None):
        self.agents = agents
        self.rule = rule
        self.patience = patience
        self.pause = pause
        self.log = log
        self.turns: list[Turn] = []
        self._writers: dict[str, tuple[str, Writer]] = {}
        self._units: dict[str, Unit] = {}
        self._tasks: set[asyncio.Task] = set()
        self._changed = asyncio.Event()
        for client in agents.values():
            client.on_event(self._tell)

    def add_writer(self, name: str, writer: Writer, agent: str | None = None) -> None:
        """`agent`: the character that it writes for. It can be left out if there is only one."""
        if agent is None:
            [agent] = self.agents
        if agent not in self.agents:
            raise ValueError(f"no agent {agent!r}")
        self._writers[name] = (agent, writer)

    async def answer(self, prompt: Any, writers: Iterable[str] | None = None) -> Turn:
        """Has the writers (all of them, or those named) answer to `prompt`, and one answer said after what is still being said. Returns as
        soon as it is picked; `said` is None if there is none."""
        names = list(self._writers if writers is None else writers)
        candidates = [Candidate(name, self._writers[name][0]) for name in names]
        turn = Turn(self, len(self.turns) + 1, prompt, candidates)
        self.turns.append(turn)
        self._note("prompt", turn=turn.number, prompt=prompt)
        began = time.monotonic()
        for candidate in candidates:
            turn._tasks[candidate] = self._start(self._write(turn, candidate))
        try:
            turn.said, by = await self._pick(turn)
        finally:
            # Also when the rule fails, or nobody waits for the answer any more.
            turn.picked = True
            for candidate in candidates:
                if candidate is not turn.said:
                    await self._drop(turn, candidate)
            self._ring()
        said = turn.said
        self._note("picked", turn=turn.number, writer=said and said.writer, agent=said and said.agent, by=by,
                   after=round(time.monotonic() - began, 3))
        if said:
            self._start(self._say(turn))
        return turn

    async def _write(self, turn: Turn, candidate: Candidate) -> None:
        client = self.agents[candidate.agent]
        try:
            async for fml in self._writers[candidate.writer][1](turn.prompt):
                unit = Unit(fml, await client.propose(fml))
                candidate.units.append(unit)
                self._units[unit.id] = unit
                self._note("proposed", turn=turn.number, writer=candidate.writer, agent=candidate.agent, unit=unit.id, fml=fml)
                self._ring()
        except Exception as error:
            # The others can still answer, and what it has written can be said.
            log.exception("writer %s failed", candidate.writer)
            self._note("failed", turn=turn.number, writer=candidate.writer, error=repr(error))
        finally:
            candidate.whole = True
            self._ring()

    async def _pick(self, turn: Turn) -> tuple[Candidate | None, str]:
        """The answer to say, and who decided: the "rule", the "patience", or "nobody"."""
        def possible() -> list[Candidate]:
            return [] if turn.stopped else [c for c in turn.candidates if not c.failed]

        # Who speaks may depend on who spoke before.
        before = [earlier for earlier in self.turns[:turn.number - 1] if not earlier.picked]
        await self._until(lambda: all(earlier.picked for earlier in before))
        deadline = time.monotonic() + self.patience
        while possible() and (left := deadline - time.monotonic()) > 0:
            now = self._changed
            try:
                # Not wait_for: that of Python 3.11 can lose a cancellation.
                async with asyncio.timeout(left):
                    picked = await _result(self.rule(possible(), turn))
            except TimeoutError:
                break
            if picked is not None and not turn.stopped:
                return picked, "rule"
            await self._until(now.is_set, deadline - time.monotonic())
        await self._until(lambda: not possible() or any(c.units for c in possible()))
        written = [c for c in possible() if c.units]
        if not written:
            return None, "nobody"
        return next((c for c in written if c.ready), written[0]), "patience"

    async def _say(self, turn: Turn) -> None:
        """Gives the sentences their place as they come, once all turns before are over."""
        said = turn.said
        before = [earlier for earlier in self.turns[:turn.number - 1] if not earlier.ended]

        def over(earlier: Turn) -> bool:
            # A character says one sentence after the other by itself: they only have to be in their order.
            mine = earlier.said is not None and earlier.said.agent == said.agent
            return earlier.ended or (mine and earlier._played)

        try:
            if not all(over(earlier) for earlier in before):
                await self._until(lambda: turn.stopped or all(over(earlier) for earlier in before))
                if turn.last_speaker != said.agent:
                    await asyncio.sleep(self.pause)
            played = 0
            while not turn.stopped:
                for unit in said.units[played:]:
                    await self._send(self.agents[said.agent].play, unit)
                    played += 1
                if said.whole:
                    break
                await self._until(lambda: len(said.units) > played or said.whole or turn.stopped)
        finally:
            turn._played = True
            self._ring()

    async def _drop(self, turn: Turn, candidate: Candidate) -> None:
        turn._tasks[candidate].cancel()
        candidate.whole = True
        for unit in candidate.units:
            if unit.state in ("proposed", "ready"):
                await self._send(self.agents[candidate.agent].revoke, unit)

    async def _send(self, what: Callable[[str], Awaitable[None]], unit: Unit) -> None:
        """Without a connection, the unit is lost, but nobody has to wait for it."""
        try:
            await what(unit.id)
        except Exception:
            if self._units.pop(unit.id, None):
                log.exception("unit %s is lost", unit.id)
                unit.state = "dead"

    def _tell(self, event: SpeechEvent) -> None:
        unit = self._units.get(event.request_id)
        if unit is None:
            return
        unit.state = event.type
        if event.type in ENDS:
            del self._units[unit.id]
        self._note(event.type, unit=unit.id, t=event.t)
        self._ring()

    def _note(self, event: str, **what: Any) -> None:
        if self.log is not None:
            line = {"time": round(time.time(), 3), "event": event} | what
            self.log.write(json.dumps(line, ensure_ascii=False, default=str) + "\n")
            self.log.flush()

    def _start(self, work: Any) -> asyncio.Task:
        task = asyncio.create_task(work)
        # The loop itself does not keep it.
        self._tasks.add(task)
        task.add_done_callback(self._tasks.discard)
        return task

    def _ring(self) -> None:
        """Something has changed."""
        self._changed.set()
        self._changed = asyncio.Event()

    async def _until(self, true: Callable[[], bool], seconds: float | None = None) -> None:
        """Waits until something is true, or the time is over."""
        deadline = None if seconds is None else time.monotonic() + seconds
        while not true():
            left = None if deadline is None else deadline - time.monotonic()
            if left is not None and left <= 0:
                return
            try:
                async with asyncio.timeout(left):
                    await self._changed.wait()
            except TimeoutError:
                return


async def _result(value: Any) -> Any:
    return await value if inspect.isawaitable(value) else value
