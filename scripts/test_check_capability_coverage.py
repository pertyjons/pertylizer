"""Counterfactual controls for the bounded registered-capability census."""
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_capability_coverage as audit


class CapabilityCoverageTests(unittest.TestCase):
    def test_new_registration_cannot_hide_behind_same_count(self):
        before = {"EngineEvent::Old": ("commands.rs", "")}
        after = {"EngineEvent::Replacement": ("commands.rs", "")}
        ledger = {"EngineEvent::Old": ("CAP-0001", "", "Discovered")}
        self.assertEqual(audit.check(before, ledger), [])
        errors = audit.check(after, ledger)
        self.assertTrue(any("uncovered registration" in e for e in errors))
        self.assertTrue(any("stale registration" in e for e in errors))

    def test_annotation_drift_is_not_migration_verification(self):
        source = {"mcp::save": ("tools.rs", "destructive")}
        ledger = {"mcp::save": ("CAP-0001", "read", "Verified")}
        self.assertTrue(any("behavior mismatch" in e for e in audit.check(source, ledger)))

    def test_comments_raw_literals_nested_fields_and_attributes(self):
        source = '''
            /* outer /* enum Choice { Fake } */ comment */
            const TEXT: &str = r###"enum Choice { Fake }"###;
            enum Choice {
                #[doc = "Comma, brace } and enum Choice { Fake }"]
                First { data: (u32, [u8; 4]) },
                Second(&'static str),
                Third = 3,
            }
        '''
        self.assertEqual(audit.enum_variants(source, "Choice"),
                         ["Choice::First", "Choice::Second", "Choice::Third"])

    def test_commented_tools_do_not_supply_real_annotations(self):
        source = '''
            // #[tool(annotations(read_only_hint = true))] fn fake() {}
            #[tool(description = "fn fake() {}", annotations(destructive_hint = false))]
            pub(crate) async fn real(&self) { let s = r#"#[tool(fake)]"#; }
        '''
        self.assertEqual(audit.mcp_tools(source), [("real", "mutating")])

    def test_missing_or_conflicting_behavior_refuses(self):
        for annotations in ("", "read_only_hint = true, destructive_hint = true"):
            with self.assertRaises(ValueError):
                audit.mcp_tools(f"#[tool(annotations({annotations}))] fn bad() {{}}")

    def test_tool_name_override_cannot_silently_reuse_function_name(self):
        with self.assertRaisesRegex(ValueError, "name override"):
            audit.mcp_tools('#[tool(name = "renamed", annotations(read_only_hint = true))] fn old() {}')

    def test_new_tool_outside_existing_tools_directory_is_discovered(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            declarations = {}
            for name, path in audit.ENUMS.items():
                declarations.setdefault(path, []).append(f"enum {name} {{ One }}")
            declarations["crates/pertylizer/src/patches/mod.rs"] = []
            declarations["crates/pertylizer/src/group_templates/mod.rs"] = []
            declarations["crates/synth_mcp/src/server/new_family.rs"] = [
                '#[tool(annotations(read_only_hint = true))] fn added_elsewhere() {}'
            ]
            for path, lines in declarations.items():
                file = root / path
                file.parent.mkdir(parents=True, exist_ok=True)
                file.write_text("\n".join(lines))
            self.assertIn("mcp::added_elsewhere", audit.registered(root))

    def test_duplicate_ledger_key_refuses(self):
        ledger = '''| ID | Surface | Capability | Reachable | Disposition | Owner | Evidence | Status |
|---|---|---|---|---|---|---|---|
| CAP-0001 | Engine | `EngineEvent::One` | source | | | | Discovered |
| CAP-0002 | Engine | `EngineEvent::One` | source | | | | Discovered |
'''
        with self.assertRaisesRegex(ValueError, "duplicate ledger registration"):
            audit.ledger_registrations(ledger)

    def test_unterminated_input_refuses(self):
        for source in ('/*', 'r##"unfinished', '"unfinished'):
            with self.assertRaises(ValueError):
                audit.tokens(source)

    def test_z_actual_repository_census_matches_ledger(self):
        source = audit.registered(audit.ROOT)
        ledger = audit.ledger_registrations((audit.ROOT / audit.LEDGER).read_text())
        self.assertEqual(audit.check(source, ledger), [])


if __name__ == "__main__":
    unittest.main()
