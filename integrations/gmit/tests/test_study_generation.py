import csv
import hashlib
import json
import tempfile
import unittest
from collections import Counter
from pathlib import Path
from unittest.mock import patch

from integrations.gmit.study_generation import generate, main, request_seed, review_draft, validate_draft_speech, validate_speech
from integrations.gmit.pure.generation import FIXED_OPENING_TEXT


class StudyGenerationTest(unittest.TestCase):
    def test_speech_fits_single_replay_turn(self):
        for invalid in ("word " * 34 + "end.", "I was thinking about", "Patient A: Fine.", "[words]", "Maybe..."):
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                validate_speech(invalid, [])
        validate_speech("Maybe.", [])
        with self.assertRaisesRegex(ValueError, "current phase"):
            validate_speech("What would you replace the beef with?", [], "Engaging")
        validate_speech("What would you replace the beef with?", [], "Planning")
        validate_draft_speech("A short draft contribution.")

    def test_draft_skips_task_only_gate_but_keeps_turn_structure(self):
        card = dict(topic="topic", paired_scope="scope", shared_context="context")
        for side in "ab":
            card[f"patient_{side}_neutral_start"] = "start"
            card[f"patient_{side}_practical_barriers"] = "time"
        review_calls = []

        class Model:
            def chat(self, messages, *, temperature, seed):
                if temperature == 0:
                    review_calls.append(seed)
                    return json.dumps({"acts": ["ACK_ENCOURAGE"], "uncertain": False})
                if temperature == 0.4:
                    return json.dumps({"act": "REFLECTION"})
                if "Your circumstances:" in messages[0]["content"]:
                    return json.dumps({"act": "PERSONAL_INFO", "text": f"My contribution is {seed}."})
                return json.dumps({"text": f"You are doing well with contribution {seed}."})

        rows = generate(Model(), card, dict(facilitator_mode="task_only", patient_pairing="BI"), [],
                        lambda row: None, base_seed=6, draft=True)
        self.assertEqual(len(rows), 61)
        self.assertEqual(review_calls, [])

    def test_posthoc_review_never_marks_non_task_as_compliant(self):
        with tempfile.TemporaryDirectory() as folder:
            destination = Path(folder)
            rows = [
                dict(speaker="Therapist", source_turn=1, text=FIXED_OPENING_TEXT, source_kind="fixed_opening", act="GREET_CLOSE", stage="Opening"),
                dict(speaker="Patient A", source_turn=2, text="My weekday meals feel rushed.", source_kind="llm", act="PERSONAL_INFO", stage="Engaging"),
                dict(speaker="Therapist", source_turn=3, text="You are doing well with this.", source_kind="llm", act="REFLECTION", stage="Engaging"),
            ]
            draft_path = destination / "draft.jsonl"
            draft_path.write_text("\n".join(json.dumps(row) for row in rows) + "\n")
            (destination / "receipt.json").write_text(json.dumps({
                "kind": "unreviewed-study-draft",
                "facilitator_mode": "task_only",
                "draft_sha256": hashlib.sha256(draft_path.read_bytes()).hexdigest(),
                "seed": 8,
                "model": "unit-model",
            }))

            class Model:
                def chat(self, messages, *, temperature, seed):
                    return json.dumps({"acts": ["REFLECTION", "ACK_ENCOURAGE"], "uncertain": False})

            review_draft(Model(), destination, base_seed=8)
            review = json.loads((destination / "review.jsonl").read_text().splitlines()[-1])
            self.assertFalse(review["pure_task"])
            self.assertFalse(review["task_only_compliant"])
            self.assertTrue(review["needs_manual_review"])
            self.assertEqual((review["draft_sha256"], review["seed"], review["model"]),
                             (hashlib.sha256(draft_path.read_bytes()).hexdigest(), 8, "unit-model"))

    def test_failed_posthoc_review_leaves_no_partial_result(self):
        with tempfile.TemporaryDirectory() as folder:
            destination = Path(folder)
            rows = [
                dict(speaker="Therapist", source_turn=1, text=FIXED_OPENING_TEXT, source_kind="fixed_opening", act="GREET_CLOSE", stage="Opening"),
                dict(speaker="Therapist", source_turn=2, text="What matters most to you?", source_kind="llm", act="ASK_INFO", stage="Engaging"),
            ]
            draft_path = destination / "draft.jsonl"
            draft_path.write_text("\n".join(json.dumps(row) for row in rows) + "\n")
            (destination / "receipt.json").write_text(json.dumps({
                "kind": "unreviewed-study-draft",
                "facilitator_mode": "task_only",
                "draft_sha256": hashlib.sha256(draft_path.read_bytes()).hexdigest(),
                "seed": 8,
                "model": "unit-model",
            }))

            class FailingModel:
                def chat(self, messages, *, temperature, seed):
                    raise RuntimeError("interrupted")

            with self.assertRaisesRegex(RuntimeError, "interrupted"):
                review_draft(FailingModel(), destination, base_seed=8)
            self.assertFalse((destination / "review.jsonl").exists())
            self.assertFalse(list(destination.glob(".review-*.jsonl")))

    def test_posthoc_review_requires_frozen_draft(self):
        with tempfile.TemporaryDirectory() as folder:
            destination = Path(folder)
            draft_path = destination / "draft.jsonl"
            draft_path.write_text("{}\n")
            (destination / "receipt.json").write_text(json.dumps({
                "kind": "unreviewed-study-draft",
                "facilitator_mode": "task_only",
                "draft_sha256": "different",
            }))
            with self.assertRaisesRegex(ValueError, "does not match"):
                review_draft(object(), destination, base_seed=8)
            self.assertFalse((destination / "review.jsonl").exists())

    def test_strict_vllm_requests_keep_existing_options(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            prefix = "integrations.gmit.study_generation."
            with patch(prefix + "OpenAICompatibleChatClient") as client, patch(prefix + "_read_openai_compatible_identity", return_value={}):
                with self.assertRaises(FileNotFoundError):
                    main(["--scenario-cards", str(root / "missing-cards.csv"), "--slots", str(root / "missing-slots.csv"),
                          "--output-dir", str(root / "result"), "--session-id", "test", "--seed", "42",
                          "--llm-provider", "openai-compatible", "--llm-base-url", "http://127.0.0.1:8000/v1"])
            self.assertEqual(client.call_args.kwargs["base_options"], {"max_tokens": 256, "seed": 42})

    def test_cells_and_silent_floor(self):
        card = dict(topic="topic-X", paired_scope="scope", shared_context="different households",
                    patient_a_neutral_start="A-start", patient_b_neutral_start="B-start",
                    patient_a_practical_barriers="A-barrier", patient_b_practical_barriers="B-barrier")
        for mode in ("task_only", "task_social"):
            calls = []

            class Model:
                def chat(self, messages, *, temperature, seed):
                    system, context = [m["content"] for m in messages]
                    calls.append((system, context))
                    if temperature == 0:
                        return json.dumps({"acts": ["ASK_INFO"], "uncertain": False})
                    if temperature == 0.4:
                        act = "NO_ACT" if mode == "task_social" and "Cycle 3 of 20." in context else "ASK_INFO"
                        return json.dumps({"act": act})
                    data = {"text": "My distinct contribution number %d." % len(calls)}
                    if "Your circumstances:" in system:
                        data["act"] = "PERSONAL_INFO"
                    return json.dumps(data)

            rows = generate(Model(), card, dict(facilitator_mode=mode, patient_pairing="BI"), [], lambda row: None, base_seed=42)
            self.assertEqual(len(rows), 61)
            self.assertEqual([r["speaker"] for r in rows[1:]], ["Patient A", "Patient B", "Therapist"]*20)
            self.assertEqual(list(Counter(r["stage"] for r in rows[1:]).values()), [15]*4)
            self.assertEqual(sum(r["source_kind"] == "floor_yield" and r["text"] == "" for r in rows), int(mode == "task_social"))
            self.assertIn("Pay attention", calls[0][0])
            self.assertIn("Take part", calls[1][0])
            self.assertIn("A-start", calls[0][0])
            self.assertIn("B-barrier", calls[1][0])
            reviews = [ctx for sys, ctx in calls if sys.startswith("Classify ALL")]
            self.assertEqual(len(reviews), 20 if mode == "task_only" else 0)
            self.assertTrue(all("topic-X" in ctx and "Current phase:" in ctx for sys, ctx in calls if not sys.startswith("Classify ALL")))
            self.assertEqual("NO_ACT" in calls[2][0], mode == "task_social")

    def test_duplicate_retries_are_reproducibly_distinct_and_revalidated(self):
        calls = []

        class Fake:
            def chat(self, messages, *, temperature, seed):
                calls.append((seed, messages[-1]["content"]))
                if len(calls) == 4:
                    raise StopIteration
                text = FIXED_OPENING_TEXT if len(calls) < 3 else "My evenings are usually rushed."
                return json.dumps({"act": "PERSONAL_INFO", "text": text})

        card = dict(topic="topic", paired_scope="scope", shared_context="context")
        for side in "ab":
            card[f"patient_{side}_neutral_start"] = "start"
            card[f"patient_{side}_practical_barriers"] = "time"
        records, audit = [], []
        with self.assertRaises(StopIteration):
            generate(Fake(), card, dict(facilitator_mode="task_only", patient_pairing="II"),
                     [], records.append, base_seed=73, audit=audit)
        self.assertEqual([r["status"] for r in audit], ["rejected", "rejected", "accepted"])
        self.assertEqual(records[-1]["text"], "My evenings are usually rushed.")
        expected = [request_seed(73, 2, "patient-act-and-speech", attempt) for attempt in (1, 2, 3)]
        self.assertEqual([s for s, _ in calls[:3]], expected)
        self.assertEqual(len(set(expected)), 3)
        self.assertNotEqual(calls[1][1], calls[2][1])
        self.assertIn("Rejected answer: " + json.dumps(FIXED_OPENING_TEXT), calls[2][1])
        self.assertEqual(audit[0]["candidate"], FIXED_OPENING_TEXT)

    def test_generator_transport_failure_audits_seed_without_private_detail(self):
        card = dict(topic="topic", paired_scope="scope", shared_context="context")
        for side in "ab":
            card[f"patient_{side}_neutral_start"] = "start"
            card[f"patient_{side}_practical_barriers"] = "time"
        audit, rows = [], []
        with patch("integrations.gmit.study_generation.OllamaChatClient") as client:
            client.chat.side_effect = ConnectionError("private diagnostic")
            with self.assertRaises(ConnectionError):
                generate(client, card, dict(facilitator_mode="task_only", patient_pairing="BB"),
                         [], rows.append, base_seed=9, audit_sink=audit.append)
        task = "patient-act-and-speech"
        self.assertEqual(audit, [dict(position=2, task=task, attempt=1,
                                      seed=request_seed(9, 2, task, 1),
                                      status="generator_unavailable")])
        self.assertEqual([row["source_kind"] for row in rows], ["fixed_opening"])

    def test_gate_retry_exhaustion_and_blinding(self):
        card = dict(topic="topic", paired_scope="scope", shared_context="context")
        for side in "ab":
            card[f"patient_{side}_neutral_start"] = "start"
            card[f"patient_{side}_practical_barriers"] = "time"
        for verdict in ("mixed", "malformed", "conflicting", "outage", "uncertain", "wrong_act"):
            reviews, record, audit = [], [], []
            class Model:
                def chat(self, messages, *, temperature, seed):
                    if temperature == 0:
                        reviews.append(json.loads(messages[-1]["content"]))
                        if verdict == "mixed":
                            acts = ["REFLECTION", "ACK_ENCOURAGE"] if len(reviews) == 1 else ["REFLECTION"]
                            return json.dumps({"acts": acts, "uncertain": False})
                        if verdict == "outage":
                            raise ConnectionError("private diagnostic")
                        if verdict == "malformed":
                            return '{"acts":"REFLECTION"}'
                        if verdict == "conflicting":
                            return '{"acts":["ACK_ENCOURAGE"],"acts":["REFLECTION"],"uncertain":false}'
                        return json.dumps({"acts": ["ASK_INFO"], "uncertain": verdict == "uncertain"})
                    if temperature == 0.4:
                        return '{"act":"REFLECTION"}'
                    if "Your circumstances:" in messages[0]["content"]:
                        if len(record) >= 4:
                            raise StopIteration
                        text = "My friend said 'great job'." if len(record) == 1 else "Shopping is difficult on weekdays."
                        return json.dumps({"act": "PERSONAL_INFO", "text": text})
                    text = "Shopping is tricky, and you did well." if not reviews else "Weekday shopping feels difficult for you."
                    return json.dumps({"text": text})
            with self.assertRaises(StopIteration if verdict == "mixed" else ValueError):
                generate(Model(), card, dict(facilitator_mode="task_only", patient_pairing="BB"), [], record.append,
                         base_seed=4, audit_sink=audit.append)
            self.assertEqual(len(reviews), 2 if verdict == "mixed" else 6)
            self.assertEqual(set(reviews[0]), {"candidate", "prior_spoken_turns"})
            self.assertIn("great job", reviews[0]["prior_spoken_turns"][1]["text"])
            self.assertTrue(all(set(t) == {"speaker", "text"} for t in reviews[0]["prior_spoken_turns"]))
            self.assertEqual(len(record), 4 if verdict == "mixed" else 3)
            self.assertEqual(sum(r["task"] == "facilitator-act" for r in audit), 1)
            checks = [r for r in audit if r["task"] == "facilitator-act-review"]
            self.assertEqual(len({r["seed"] for r in checks}), len(checks))
            self.assertIn("Shopping is tricky, and you did well.", json.dumps(audit))
            self.assertNotIn("Shopping is tricky, and you did well.", json.dumps(record))
            if verdict == "mixed":
                self.assertEqual([r["status"] for r in checks], ["forbidden_act", "accepted"])
            else:
                status = {"malformed": "invalid_verdict", "conflicting": "invalid_verdict",
                          "outage": "reviewer_unavailable", "uncertain": "uncertain",
                          "wrong_act": "selected_act_missing"}[verdict]
                self.assertEqual([r["status"] for r in checks], [status] * 6)

    def test_failed_cli_keeps_private_journal_without_publishing(self):
        class InvalidReviewer:
            def chat(self, messages, *, temperature, seed):
                if temperature == 0:
                    return "unavailable verdict"
                if temperature == 0.4:
                    return '{"act":"REFLECTION"}'
                if "Your circumstances:" in messages[0]["content"]:
                    return json.dumps({"act": "PERSONAL_INFO", "text": f"My regular shift starts at {seed}."})
                return '{"text":"Your routine depends on your shift."}'

        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            card = dict(scenario_id="SC01", topic="topic", paired_scope="scope", shared_context="context")
            for side in "ab":
                card[f"patient_{side}_neutral_start"] = "start"
                card[f"patient_{side}_practical_barriers"] = "time"
            slot = dict(session_id="test", condition_id="C4", scenario_id="SC01", facilitator_mode="task_only",
                        patient_pairing="BB", session_replicate="1")
            for name, records in (("cards", [card]), ("slots", [dict(slot,phase=p) for p in ("Engaging","Planning")])):
                with (root/name).open("w", newline="", encoding="utf-8") as handle:
                    writer = csv.DictWriter(handle, fieldnames=records[0])
                    writer.writeheader()
                    writer.writerows(records)
            prefix = "integrations.gmit.study_generation."
            with patch(prefix+"OllamaChatClient", return_value=InvalidReviewer()), patch(prefix+"_read_ollama_identity", return_value={}), patch(prefix+"load_fewshot_asset", return_value=([], {})):
                with self.assertRaisesRegex(ValueError, "exhausted"):
                    main(["--slots", str(root/"slots"), "--scenario-cards", str(root/"cards"), "--output-dir",
                          str(root/"result"), "--session-id", "test", "--seed", "42"])
            self.assertFalse((root/"result").exists())
            request_file, = root.glob("result.attempt-*/requests.jsonl")
            entries = [json.loads(s) for s in request_file.read_text().splitlines()]
            self.assertEqual(sum(r["status"]=="invalid_verdict" for r in entries), 6)
