#!/usr/bin/env python3
"""Offline fixtures for the Rust layer checker."""
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).with_name("check-architecture.py")


class Layers(unittest.TestCase):
    def check(self, files, ok):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name, source in files.items():
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(source)
            result = subprocess.run([sys.executable, "-B", SCRIPT, root],
                                    text=True, capture_output=True)
            self.assertEqual(result.returncode, 0 if ok else 1, result.stderr)
            return result.stderr

    def test_sizes_count_physical_lines_without_blocking_large_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "main.rs").write_text("mod queue;\nmod ui;")
            (root / "queue.rs").write_text("// comment\n\n" * 500)
            (root / "ui").mkdir()
            (root / "ui/view.rs").write_text("\n" * 1001)
            result = subprocess.run([sys.executable, "-B", SCRIPT, "--sizes", root],
                                    text=True, capture_output=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn("2003 lines", result.stdout)
            self.assertIn("1 over 1000", result.stdout)
            self.assertIn("1001  ui/view.rs", result.stdout)
            self.assertLess(result.stdout.index("ui/view.rs"), result.stdout.index("queue.rs"))

    def test_same_layer_and_downward_dependencies(self):
        self.check({
            "main.rs": "mod ui; mod queue; mod runtime; mod timed; mod model; ui::run();",
            "ui/view/workspace.rs": "use crate::{queue::{self, Job}, timed::Resolution};",
            "queue/list.rs": "use super::{Queue, Job}; use crate::runtime;",
            "runtime.rs": "use crate::{validation, timed};",
            "timeline/parser.rs": "use crate::{timed, model::{Request, Mode}}; use super::*;",
            "json.rs": "mod tests { use super::*; }",
            "i18n.rs": "impl crate::model::Mode {} fn set() { crate::json::write_json(); }",
        }, True)

    def test_external_runners_are_workflows(self):
        for name in ("ltx", "wan", "hunyuan"):
            with self.subTest(name=name):
                self.check({"main.rs": f"mod {name};", f"{name}.rs": "use crate::timeline;",
                            "runtime.rs": f"use crate::{name};"}, True)
                issues = self.check({f"{name}.rs": "use crate::validation;"}, False)
                self.assertIn(f"{name} -> validation", issues)

    def test_tools_do_not_import_engine_backend(self):
        self.check({"backend.rs": "pub use crate::tools::file;"}, True)
        self.check({"tools.rs": "use crate::backend;"}, False)

    def test_grouped_imports_direct_calls_and_aliases(self):
        issues = self.check({
            "timed.rs": "use crate::{model::{Request, Mode},\n queue::{self, Job}, ui as views};",
            "backend.rs": "pub use {crate::runtime, crate::validation as check};",
            "runtime.rs": "fn run() { crate /* path */ :: production::run(); }",
            "queue/list.rs": "use ui::Studio;",
            "timeline/parser.rs": "use super::super::{model, download};",
        }, False)
        for item in ("timed.rs:2", "queue", "ui", "runtime", "validation", "production", "download",
                     "queue/list.rs:1", "timeline/parser.rs:1"):
            self.assertIn(item, issues)

    def test_super_paths_and_root_globs(self):
        self.check({
            "timeline/mod.rs": "mod tests { use super::*; use super::parser; }",
            "timeline/parser.rs": "use super::helper; use super::super::timed;",
        }, True)
        for source in (
            "use crate::*;",
            "use super::*;",
            "mod tests { use super::super::ui; }",
            "fn f() { super::runtime::run(); }",
            "use crate::{model, r#queue as tasks};",
        ):
            with self.subTest(source=source):
                issues = self.check({"timed.rs": source}, False)
                self.assertIn("timed.rs:1", issues)

    def test_root_aliases_and_nested_use_groups_cannot_hide_back_edges(self):
        for source in ("use crate as root;", "use super as root;", "mod tests { use super::super as root; }", "use crate::{{queue, ui}, model};",
                       "use crate::{self as root, model};", "use super::{self as root};",
                       "use {model::Mode, {queue::Job, ui::Page}};", "use crate::{{*}};"):
            with self.subTest(source=source):
                self.check({"timed.rs": source}, False)
        self.check({"timed.rs": "use crate::model::{self as rules, Mode}; use crate::tools as t;"}, True)

    def test_foundation_and_domain_edges(self):
        for path, target in [("validation.rs", "runtime"), ("storage.rs", "backend"),
                             ("model.rs", "ui"), ("config.rs", "engine_session")]:
            with self.subTest(path=path):
                self.check({path: f"use crate::{target};"}, False)

    def test_comments_and_literals(self):
        self.check({"backend.rs": r'''
            // crate::queue
            /* /* use crate::ui; */ crate::runtime */
            fn demo<'a>(s: &'a str) {
                let _ = ('"', b'"', '\'', "foo \" crate::queue", b"crate::ui");
                let _ = br##" // " # crate::ui "##;
                let _ = r"crate::validation";
                let _ = r###"use crate::{queue, ui};
                    "## crate::runtime /* "###;
            }
        '''}, True)
        issues = self.check({"backend.rs": 'let _ = r#"/* " "#;\ncrate::ui::run();'}, False)
        self.assertIn("backend.rs:2", issues)

    def test_unknown_modules_and_foundation_invariants(self):
        issues = self.check({
            "main.rs": "mod runtime; pub(crate) mod mystery {}",
            "new_thing/mod.rs": "",
            "json.rs": 'fn write() { tr!("key"); }',
            "model/capabilities.rs": "use crate::i18n;",
            "i18n.rs": "use crate::storage;",
        }, False)
        for item in ("mystery", "new_thing", "json.rs:1", "model/capabilities.rs:1", "storage"):
            self.assertIn(item, issues)


if __name__ == "__main__":
    unittest.main()
