"""Guarded selector CRUD: modes, identity, backup retention and save/reload/readback."""
import argparse
import base64
import importlib.util
import json
from pathlib import Path
import struct
import tempfile
import unittest
from unittest.mock import patch
import zlib

SOURCE = Path(__file__).resolve().parents[1] / "src/selector/store.py"
spec = importlib.util.spec_from_file_location("selector_store", SOURCE)
store = importlib.util.module_from_spec(spec)
spec.loader.exec_module(store)


def png():
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xffffffff)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 1, 1, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(b"\0\xff\0\0")) + chunk(b"IEND", b"")


class SelectorStoreTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.app = self.root / "app"
        self.app.mkdir()
        (self.app / "package.json").write_text('{"uuid":"app-id"}', encoding="utf-8")
        self.original = (b'<?xml version="1.0" encoding="utf-8"?>\r\n'
                         b'<repository xmlns:x="rpa://selector/core"><!-- untouched -->\r\n'
                         b'<group id="group" type="Web" processName="chrome"><selector id="old" name="old" type="simple" version="2" custom="keep">'
                         b'<web x:name="button"><optional /></web><xpath enable="true"><segment value="//button" /></xpath>'
                         b'<future answer="42"><value><![CDATA[keep <exact> bytes]]></value></future></selector>'
                         b'<selector id="other" name="other"><future /></selector></group>'
                         b'<group id="empty" type="Web" processName="chrome" /></repository>')
        self.file = self.app / "selectorsV2.xml"
        self.file.write_bytes(self.original)
        self.bundle = dict(schema="xbot-web-selector/1", borders_removed=True, name="new", locator_mode="regular",
                           count=1, screenshot_scope="element", title='标题 & "引用"',
                           path=[dict(name="button", selected=True, attributes=[dict(name="aria-label", value='A & "B"\nC', required=True, operator="equal")])],
                           xpath_segments=['//button[@id="new"]'], screenshot=dict(image_base64=base64.b64encode(png()).decode()))
        self.args = argparse.Namespace(app_dir=str(self.app), app_id="app-id", file=str(self.root / "capture.json"),
                                       out=str(self.root / "receipt.json"), group="group", id=None, cli="cli",
                                       shell_cli="shadowbot-test-shell", backup_root=str(self.root / "backups"))

    def apply(self):
        Path(self.args.file).write_text(json.dumps(self.bundle), encoding="utf-8")
        bundle, image, dimensions = store.read_capture(self.args.file)
        selector_id = self.args.id or "new-id"
        image_name = "test-image.png"
        def planner(original):
            return store.plan_import(original, bundle, selector_id, ".dev\\screenshot\\" + image_name, self.args), dict(
                id=selector_id, name=bundle["name"], locator_mode=bundle["locator_mode"], expected_xpath=bundle["xpath_segments"])
        with patch.object(store, "editor_session", return_value=None) as closed:
            report = store.apply_transaction(self.args, planner, image, dimensions, image_name)
            self.assertEqual(closed.call_count, 2)
        return report

    def test_create_regular_preserves_all_existing_records_and_generates_real_png(self):
        result = self.apply()
        data = self.file.read_bytes()
        self.assertEqual(Path(result["backup"]).read_bytes(), self.original)
        self.assertEqual(Path(result["screenshot"]).read_bytes(), png())
        self.assertIn(b'<future answer="42"><value><![CDATA[keep <exact> bytes]]></value></future>', data)
        node = next(n for n in store.parse_xml(data) if n["tag"] == "selector" and n["attrs"].get("id") == result["id"])
        self.assertNotIn(b"<xpath", data[node["begin"]:node["end"]])
        attr = next(n for n in node["children"] if n["tag"] == "web")["attrs"]
        self.assertEqual(attr["aria-label"], 'A & "B"\nC')
        self.assertEqual(data.replace(data[node["begin"]:node["end"]] + b"\n", b""), self.original)

    def test_update_regular_removes_enabled_xpath_but_preserves_identity_and_unknown_fields(self):
        self.args.group, self.args.id, self.bundle["name"] = None, "old", "old"
        self.apply()
        data = self.file.read_bytes()
        self.assertNotIn(b"<xpath", data)
        self.assertIn(b'id="old" name="old" type="simple" version="2" custom="keep"', data)
        self.assertIn(b'<future answer="42"><value><![CDATA[keep <exact> bytes]]></value></future>', data)
        self.assertIn(b'<selector id="other" name="other"><future /></selector>', data)

    def test_xpath_retains_normal_nodes_and_frame_segments(self):
        self.bundle["locator_mode"] = "xpath"
        self.bundle["xpath_segments"] = ['//iframe[@title="outer"]', '//button[@id="new"]']
        self.apply()
        nodes = store.parse_xml(self.file.read_bytes())
        node = next(n for n in nodes if n["tag"] == "selector" and n["attrs"].get("name") == "new")
        self.assertTrue(any(n["tag"] == "web" for n in node["children"]))
        xpath = next(n for n in node["children"] if n["tag"] == "xpath")
        self.assertEqual(xpath["attrs"]["enable"], "true")
        self.assertEqual([n["attrs"]["value"] for n in xpath["children"]], self.bundle["xpath_segments"])

    def test_similar_group_uses_the_native_semantic_marker_in_both_modes(self):
        for mode in ("regular", "xpath"):
            with self.subTest(mode=mode):
                args = argparse.Namespace(group="group", id=None)
                bundle = dict(self.bundle, locator_mode=mode, count=10, sample_count=2)
                data = store.plan_import(self.original, bundle, "new-group", "group.png", args)
                node = store.find_element(store.parse_xml(data), "new-group")
                semantic = [n for n in node["children"] if n["tag"] == "semantic"]
                self.assertEqual([n["attrs"] for n in semantic],
                                 [dict(status="disabledSimilarElement", image="", desc="")])
                self.assertEqual(node["attrs"]["type"], "simple")

    def test_recapture_updates_similar_marker_and_preserves_other_metadata(self):
        original = self.original.replace(b'<future answer="42">',
            b'<semantic status="enabled" image="old.png" desc="old" /><future answer="42">')
        args = argparse.Namespace(group=None, id="old")
        bundle = dict(self.bundle, name="old", count=10, sample_count=2)
        grouped = store.plan_import(original, bundle, "old", "group.png", args)
        self.assertIn(b'<semantic status="disabledSimilarElement" image="" desc="" />', grouped)
        self.assertNotIn(b'old.png', grouped)
        single = store.plan_import(grouped, dict(self.bundle, name="old"), "old", "single.png", args)
        self.assertNotIn(b'disabledSimilarElement', single)
        self.assertIn(b'<semantic status="disabled" image="" desc="" />', single)
        self.assertIn(b'<future answer="42"><value><![CDATA[keep <exact> bytes]]></value></future>', single)
        self.assertIn(b'custom="keep"', single)

    def test_empty_group_can_receive_first_element(self):
        self.args.group = "empty"
        report = self.apply()
        nodes = store.parse_xml(self.file.read_bytes())
        node = next(n for n in nodes if n["tag"] == "selector" and n["attrs"].get("id") == report["id"])
        self.assertEqual(node["parent"]["attrs"]["id"], "empty")

    def test_rejects_rename_duplicate_name_corrupt_image_and_incomplete_cleanup(self):
        for change in ("rename", "duplicate", "png", "cleanup"):
            with self.subTest(change=change):
                self.setUp()
                if change == "rename": self.args.id, self.args.group = "old", None
                if change == "duplicate": self.bundle["name"] = "old"
                if change == "png": self.bundle["screenshot"]["image_base64"] = base64.b64encode(png()[:-3]).decode()
                if change == "cleanup": self.bundle["borders_removed"] = False
                with self.assertRaises(ValueError): self.apply()
                self.assertEqual(self.file.read_bytes(), self.original)

    def test_refuses_busy_editor_and_concurrent_store_changes(self):
        Path(self.args.file).write_text(json.dumps(self.bundle), encoding="utf-8")
        def planner(original): return original + b"\n", {}
        with patch.object(store, "editor_session", side_effect=ValueError("editor busy")):
            with self.assertRaisesRegex(ValueError, "editor busy"): store.apply_transaction(self.args, planner)
        self.assertEqual(self.file.read_bytes(), self.original)
        calls = []
        def drift(*_, **__):
            calls.append(1)
            if len(calls) == 2: self.file.write_bytes(self.original + b"\n<!-- concurrent -->")
        with patch.object(store, "editor_session", side_effect=drift):
            with self.assertRaisesRegex(ValueError, "发生变化"): store.apply_transaction(self.args, planner, png(), (1, 1), "drift.png")
        self.assertTrue(self.file.read_bytes().endswith(b"<!-- concurrent -->"))
        self.assertFalse(list((self.app / ".dev/screenshot").glob("*.png")))

    def test_operator_namespaces_belong_on_repository_not_locator_nodes(self):
        self.bundle["path"][0]["attributes"][0]["operator"] = "contains"
        self.apply()
        nodes = store.parse_xml(self.file.read_bytes())
        self.assertEqual(nodes[0]["attrs"]["xmlns:contains"], "rpa://selector/operator/contains")
        for node in nodes:
            if node["tag"] in ("web", "optional"):
                self.assertFalse(any(key.startswith("xmlns:") for key in node["attrs"]))

    def test_open_editor_saves_existing_edits_replans_reloads_and_verifies(self):
        Path(self.args.file).write_text(json.dumps(self.bundle), encoding="utf-8")
        saved_original = self.original.replace(b'answer="42"', b'answer="43"')
        saves = []
        def save(*args, **_):
            self.assertEqual(args[1:3], ("app", "save"))
            saves.append(1)
            if len(saves) == 1:
                self.file.write_bytes(saved_original)
        with patch.object(store, "editor_session", return_value={"has_unsaved_changes":True}), \
             patch.object(store, "verify_open_directory"), patch.object(store, "cli_call", side_effect=save), \
             patch.object(store, "native", side_effect=[{"success":True}, {"result":[dict(success=True,name="new",xpath=self.bundle["xpath_segments"])]}]) as native:
            report = store.apply_transaction(self.args, lambda original: (
                store.plan_import(original, self.bundle, "new-id", "new.png", self.args),
                dict(name="new", expected_xpath=self.bundle["xpath_segments"])))
        self.assertEqual(len(saves), 2)
        self.assertEqual(Path(report["backup"]).read_bytes(), saved_original)
        self.assertEqual([c.args[1] for c in native.call_args_list], ['xbot-bash app reload', 'xbot-bash selector get --name "new"'])
        self.assertTrue(all(report[key] for key in ("ok", "applied", "saved_existing_changes", "reloaded", "readback_verified", "persisted_verified")))

    def test_new_edits_after_write_stop_reload_without_rolling_back(self):
        Path(self.args.file).write_text(json.dumps(self.bundle), encoding="utf-8")
        calls = []
        def session(*_, **__):
            calls.append(1)
            if len(calls) == 3: raise ValueError("new unsaved edits")
            return {"has_unsaved_changes":False}
        with patch.object(store, "editor_session", side_effect=session), patch.object(store, "verify_open_directory"), \
             patch.object(store, "native") as native:
            with self.assertRaisesRegex(ValueError, "new unsaved edits"):
                store.apply_transaction(self.args, lambda original: (original + b"\n", {}), png(), (1, 1), "partial.png")
        native.assert_not_called()
        report = json.loads(Path(self.args.out).read_text("utf-8"))
        self.assertTrue(report["applied"])
        self.assertFalse(report["ok"] or report["reloaded"])
        self.assertNotEqual(self.file.read_bytes(), self.original)
        self.assertTrue(Path(report["screenshot"]).is_file())

    def test_reload_failure_or_wrong_readback_keeps_partial_receipt(self):
        for wrong_readback in (False, True):
            with self.subTest(wrong_readback=wrong_readback):
                self.setUp()
                Path(self.args.file).write_text(json.dumps(self.bundle), encoding="utf-8")
                result = [{"success":True}, {"result":[dict(success=True,name="new",xpath=["wrong"])]}] if wrong_readback else RuntimeError("reload timeout")
                with patch.object(store, "editor_session", return_value={"has_unsaved_changes":False}), \
                     patch.object(store, "verify_open_directory"), patch.object(store, "native", side_effect=result), \
                     patch.object(store, "cli_call") as save:
                    with self.assertRaises((RuntimeError, ValueError)):
                        store.apply_transaction(self.args, lambda original: (original + b"\n", dict(
                            name="new", expected_xpath=self.bundle["xpath_segments"])), png(), (1, 1), "partial.png")
                save.assert_not_called()
                report = json.loads(Path(self.args.out).read_text("utf-8"))
                self.assertTrue(report["applied"])
                self.assertFalse(report["readback_verified"] or report["persisted_verified"] or report["ok"])
                self.assertEqual(report["reloaded"], True if wrong_readback else None)
                self.assertTrue(Path(report["screenshot"]).is_file())

    def test_session_guard_rejects_new_edits_wrong_app_and_running_task(self):
        idle = dict(hasStudioOpened=True, hasRunningTask=False, studioEngineStatus="none")
        app = dict(app_id="app-id", has_unsaved_changes=False)
        for state, current in ((dict(idle,hasRunningTask=True),app), (idle,dict(app,app_id="wrong")),
                               (idle,dict(app,has_unsaved_changes=True))):
            with self.subTest(state=state,current=current), patch.object(store,"cli_call",side_effect=[state,dict(app=current)]):
                with self.assertRaises(ValueError): store.editor_session(self.args, opened=True, clean=True)

    def direct_args(self, operation, **kwargs):
        values = dict(vars(self.args), operation=operation, target="old", name=None, query=None,
                      ref=[], browser=None, locator_mode=None, expect_app=None,
                      details=False, limit=50, offset=0, group=None, id=None, file=None)
        values.update(kwargs)
        return argparse.Namespace(**values)

    def direct(self, args, readback=None, dirty=False):
        Path(self.args.file).write_text(json.dumps(self.bundle), encoding="utf-8")
        args.user_id = "994115202798874624"
        with patch.object(store, "current_project", return_value=dict(has_unsaved_changes=dirty)), \
             patch.object(store, "editor_session", return_value=dict(has_unsaved_changes=False)), \
             patch.object(store, "verify_open_directory"), \
             patch.object(store, "cli_call", return_value={}) as cli, \
             patch.object(store, "native", side_effect=[dict(success=True), dict(result=readback or [])]):
            report = store.direct_operation(args)
        return report, cli

    def test_direct_create_resolves_group_name_and_persists_in_open_editor(self):
        self.file.write_bytes(self.original.replace(b'id="group" type=', 'id="group" name="业务按钮" type='.encode()))
        report, _ = self.direct(self.direct_args("create", group="业务按钮", file=self.args.file),
                                [dict(success=True, name="new", xpath=self.bundle["xpath_segments"])])
        self.assertEqual((report["group_id"], report["group"]), ("group", "业务按钮"))
        self.assertTrue(report["applied"] and report["reloaded"] and report["persisted_verified"])
        self.assertEqual(report["command"], "selector.create")

    def test_direct_update_renames_moves_and_preserves_unknown_xml_and_id(self):
        report, _ = self.direct(self.direct_args("update", name='新名 & "引用"', group="empty"),
                                [dict(success=True, name='新名 & "引用"')])
        raw = self.file.read_bytes()
        node = store.find_element(store.parse_xml(raw), "old")
        self.assertEqual(node["attrs"]["name"], '新名 & "引用"')
        self.assertEqual(store.web_group(node)["attrs"]["id"], "empty")
        self.assertEqual(report["id"], "old")
        self.assertIn(b'<future answer="42"><value><![CDATA[keep <exact> bytes]]></value></future>', raw)
        self.assertIn(b'<selector id="other" name="other"><future /></selector>', raw)

    def test_direct_update_capture_preserves_identity_and_uses_capture_mode(self):
        self.bundle["locator_mode"] = "regular"
        report, _ = self.direct(self.direct_args("update", file=self.args.file),
                                [dict(success=True, name="old", xpath=self.bundle["xpath_segments"])])
        raw = self.file.read_bytes()
        self.assertEqual((report["id"], report["name"], report["group_id"]), ("old", "old", "group"))
        self.assertNotIn(b"<xpath", raw)

    def test_direct_delete_only_removes_exact_target_and_keeps_other_records(self):
        node = store.find_element(store.parse_xml(self.original), "old")
        expected = self.original[:node["begin"]] + self.original[node["end"]:]
        report, _ = self.direct(self.direct_args("delete", target="old", group="group"),
                                [dict(success=False, code="selector_not_found")])
        self.assertEqual(self.file.read_bytes(), expected)
        self.assertTrue(report["deleted"] and report["readback_verified"])
        self.assertEqual(Path(report["backup"]).read_bytes(), self.original)

    def test_direct_search_group_id_details_and_pagination_do_not_save(self):
        report, cli = self.direct(self.direct_args("search", query="OLD", group="group", details=True), dirty=True)
        self.assertEqual(report["total"], 1)
        self.assertEqual(report["items"][0]["id"], "old")
        self.assertIn("locator_xml", report["items"][0])
        self.assertIn("warning", report)
        cli.assert_not_called()
        self.assertEqual(self.file.read_bytes(), self.original)

    def test_direct_search_id_ignores_name_and_limits_results(self):
        report, _ = self.direct(self.direct_args("search", id="other", offset=1, limit=1))
        self.assertEqual(report["total"], 1)
        self.assertEqual(report["items"], [])

    def test_direct_rejects_ambiguous_name_missing_id_and_wrong_group(self):
        duplicate = self.original.replace(b'name="other"', b'name="duplicate"').replace(b'name="old"', b'name="duplicate"')
        for raw, target, group, code in ((duplicate,"duplicate",None,"SELECTOR_AMBIGUOUS"),
                                         (self.original,"missing",None,"SELECTOR_NOT_FOUND"),
                                         (self.original,"old","empty","SELECTOR_NOT_FOUND")):
            with self.subTest(target=target, group=group):
                with self.assertRaises(store.SelectorError) as error:
                    store.find_element(store.parse_xml(raw), target, group)
                self.assertEqual(error.exception.code, code)

    def test_direct_create_without_group_creates_page_title_group_atomically(self):
        report, _ = self.direct(self.direct_args("create", file=self.args.file),
                                [dict(success=True, name="new", xpath=self.bundle["xpath_segments"])])
        self.assertEqual(report["group"], self.bundle["title"])
        self.assertTrue(report["group_created"])
        raw = self.file.read_bytes()
        nodes = store.parse_xml(raw)
        group = store.find_group(nodes, report["group_id"])
        self.assertEqual(group["attrs"]["name"], self.bundle["title"])
        self.assertEqual(store.web_group(store.find_element(nodes, report["id"]))["attrs"]["id"], report["group_id"])
        self.assertEqual(raw[:group["begin"]] + raw[group["end"] + 1:], self.original)
        self.assertEqual(Path(report["backup"]).read_bytes(), self.original)

    def test_direct_create_reuses_exact_web_title_group(self):
        self.bundle["title"] = "预约工作台"
        self.file.write_bytes(self.original.replace(b'id="empty" type=', 'id="empty" name="预约工作台" type='.encode()))
        report, _ = self.direct(self.direct_args("create", file=self.args.file),
                                [dict(success=True, name="new", xpath=self.bundle["xpath_segments"])])
        self.assertEqual(report["group_id"], "empty")
        self.assertFalse(report["group_created"])

    def test_direct_create_title_group_in_an_empty_repository(self):
        self.file.write_bytes(b'<repository xmlns:x="rpa://selector/core" />')
        report, _ = self.direct(self.direct_args("create", file=self.args.file),
                                [dict(success=True, name="new", xpath=self.bundle["xpath_segments"])])
        self.assertTrue(report["group_created"])
        nodes = store.parse_xml(self.file.read_bytes())
        self.assertEqual(store.web_group(store.find_element(nodes, report["id"]))["parent"]["tag"], "repository")

    def test_direct_create_reuses_first_web_title_group_when_names_repeat(self):
        self.bundle["title"] = "重复"
        original = self.original.replace(b'type="Web"', 'name="重复" type="Web"'.encode())
        original = original.replace(b'<!-- untouched -->',
                                    '<!-- untouched --><group id="native" name="重复" type="Windows" />'.encode())
        self.file.write_bytes(original)
        report, _ = self.direct(self.direct_args("create", file=self.args.file),
                                [dict(success=True, name="new", xpath=self.bundle["xpath_segments"])])
        self.assertEqual((report["group_id"], report["group"]), ("group", "重复"))
        self.assertFalse(report["group_created"])
        raw = self.file.read_bytes()
        nodes = store.parse_xml(raw)
        node = store.find_element(nodes, report["id"])
        self.assertEqual(store.web_group(node)["attrs"]["id"], "group")
        self.assertEqual(raw[:node["begin"]] + raw[node["end"] + 1:], original)
        self.assertEqual(Path(report["backup"]).read_bytes(), original)

    def test_title_group_rejects_empty_title(self):
        self.bundle["title"] = "  "
        with self.assertRaisesRegex(ValueError, "标题为空"):
            self.direct(self.direct_args("create", file=self.args.file))
        self.assertEqual(self.file.read_bytes(), self.original)

    def test_failed_capture_does_not_create_title_group(self):
        self.bundle["borders_removed"] = False
        with self.assertRaisesRegex(ValueError, "截图清理"):
            self.direct(self.direct_args("create", file=self.args.file))
        self.assertEqual(self.file.read_bytes(), self.original)

    def test_open_transaction_limits_shell_state_to_mutation_boundaries(self):
        Path(self.args.file).write_text(json.dumps(self.bundle), encoding="utf-8")
        calls = []
        def cli(_args, *command, **_):
            calls.append(command)
            if command == ("state",):
                return dict(hasStudioOpened=True, hasRunningTask=False, studioEngineStatus="idle")
            if command == ("app", "current"):
                return dict(app=dict(app_id="app-id", has_unsaved_changes=False))
            return {}
        with patch.object(store, "cli_call", side_effect=cli), patch.object(store, "verify_open_directory"), \
             patch.object(store, "native", side_effect=[{}, dict(result=[dict(success=True, name="new", xpath=self.bundle["xpath_segments"])])]):
            store.apply_transaction(self.args, lambda original: (original + b"\n", dict(name="new")))
        self.assertEqual(calls.count(("state",)), 3)
        self.assertEqual(calls.count(("app", "current")), 4)

    def test_lightweight_session_still_rejects_changed_app_and_dirty_editor(self):
        for app in [dict(app_id="wrong", has_unsaved_changes=False), dict(app_id="app-id", has_unsaved_changes=True)]:
            with patch.object(store, "cli_call", return_value=dict(app=app)) as cli:
                with self.assertRaises(ValueError):
                    store.editor_session(self.args, opened=True, clean=True, check_runtime=False)
                cli.assert_called_once_with(self.args, "app", "current")

    def test_direct_plan_rejects_file_drift_before_write(self):
        args = self.direct_args("delete")
        args.store_hash, args.group_id = store.digest(self.original), None
        with self.assertRaisesRegex(ValueError, "发生变化"):
            store.plan_direct(self.original + b"\n", args, None, "old", None)

    def test_direct_changes_during_capture_are_not_saved_or_overwritten(self):
        args = self.direct_args("update", name="renamed")
        args.store_hash, args.group_id, args.direct = store.digest(self.original), None, True
        def planner(raw): return store.plan_direct(raw, args, None, "old", None)
        with patch.object(store, "editor_session", return_value=dict(has_unsaved_changes=True)), \
             patch.object(store, "verify_open_directory"), patch.object(store, "cli_call") as cli:
            with self.assertRaisesRegex(ValueError, "新的未保存编辑"):
                store.apply_transaction(args, planner)
            cli.assert_not_called()
        self.assertEqual(self.file.read_bytes(), self.original)


    def test_current_project_automatically_resolves_app_and_rejects_assertion_mismatch(self):
        app_id = "67ac2e6f-e8ef-4b40-b52c-77fe90037020"
        root = self.root / "ShadowBot/users/994115202798874624/apps" / app_id / "xbot_robot"
        root.mkdir(parents=True)
        (root / "package.json").write_text(json.dumps(dict(uuid=app_id)), encoding="utf-8")
        args = self.direct_args("search", expect_app=app_id)
        def call(_args, *command):
            return dict(hasStudioOpened=True) if command == ("state",) else dict(app=dict(app_id=app_id, has_unsaved_changes=False))
        with patch.dict(store.os.environ, LOCALAPPDATA=str(self.root)), patch.object(store, "cli_call", side_effect=call), \
             patch.object(store, "current_user_id", return_value="994115202798874624"):
            store.current_project(args)
            self.assertEqual(Path(args.app_dir), root.resolve())
            self.assertEqual(args.app_id, app_id)
            args.expect_app = "another-app"
            with self.assertRaisesRegex(ValueError, "不一致"): store.current_project(args)

    def test_same_uuid_in_two_accounts_only_changes_the_logged_in_copy(self):
        app_id = "67ac2e6f-e8ef-4b40-b52c-77fe90037020"
        copies = [self.root / "ShadowBot/users" / user / "apps" / app_id / "xbot_robot"
                  for user in ("80079229306470400", "917981062735835136")]
        for root in copies:
            root.mkdir(parents=True)
            (root / "package.json").write_text(json.dumps(dict(uuid=app_id)), encoding="utf-8")
            (root / "selectorsV2.xml").write_bytes(self.original)
        copies[0].parent.with_name(app_id + "_temp").mkdir()
        args = self.direct_args("delete", target="old", expect_app=app_id)
        def cli(_args, *command, **_):
            if command == ("app", "current"):
                return dict(app=dict(app_id=app_id, has_unsaved_changes=False))
            return dict(hasStudioOpened=True, hasRunningTask=False, studioEngineStatus="idle")
        with patch.dict(store.os.environ, LOCALAPPDATA=str(self.root)), \
             patch.object(store, "cli_call", side_effect=cli), \
             patch.object(store, "current_user_id", return_value="917981062735835136"), \
             patch.object(store, "native", side_effect=[{}, dict(result=[])]):
            report = store.direct_operation(args)
        self.assertEqual(Path(args.app_dir), copies[1].resolve())
        self.assertEqual((copies[0] / "selectorsV2.xml").read_bytes(), self.original)
        self.assertNotIn(b'id="old"', (copies[1] / "selectorsV2.xml").read_bytes())
        self.assertEqual(report["user_id"], "917981062735835136")
        self.assertEqual(Path(report["project_dir"]), copies[1].resolve())

    def test_missing_current_account_copy_never_falls_back_to_another_account(self):
        app_id = "67ac2e6f-e8ef-4b40-b52c-77fe90037020"
        other = self.root / "ShadowBot/users/80079229306470400/apps" / app_id / "xbot_robot"
        other.mkdir(parents=True)
        (other / "package.json").write_text(json.dumps(dict(uuid=app_id)), encoding="utf-8")
        with patch.dict(store.os.environ, LOCALAPPDATA=str(self.root)), \
             patch.object(store, "cli_call", return_value=dict(app=dict(app_id=app_id))), \
             patch.object(store, "current_user_id", return_value="917981062735835136"):
            with self.assertRaisesRegex(ValueError, "不能使用其他账号"):
                store.current_project(self.direct_args("search"))

    def test_account_resolution_uses_the_client_login_and_rejects_unknown_identity(self):
        for data, expected in ((dict(loggedIn=True, userId="917981062735835136"), "917981062735835136"),
                               (dict(loggedIn=True, userId=917981062735835136), "917981062735835136"),
                               (dict(loggedIn=False, userId="917981062735835136"), None),
                               (dict(loggedIn=True, userId="../other"), None),
                               (dict(loggedIn=True, userId=True), None), ({}, None)):
            response = argparse.Namespace(returncode=0, stdout=json.dumps(dict(ok=True, data=data)), stderr="")
            with self.subTest(data=data), patch.object(store.subprocess, "run", return_value=response) as run:
                if expected:
                    self.assertEqual(store.current_user_id(self.args), expected)
                else:
                    with self.assertRaises(store.SelectorError): store.current_user_id(self.args)
                self.assertEqual(run.call_args.args[0], [self.args.shell_cli, "auth", "current", "--timeout", "10s"])

    def test_same_uuid_account_switch_is_rejected_before_using_the_old_directory(self):
        self.args.user_id = "80079229306470400"
        with patch.object(store, "cli_call", return_value=dict(app=dict(app_id="app-id", has_unsaved_changes=False))), \
             patch.object(store, "current_user_id", return_value="917981062735835136"):
            with self.assertRaisesRegex(ValueError, "账号已切换"):
                store.editor_session(self.args, opened=True, check_runtime=False)

    def test_ref_update_automatically_captures_screenshot_and_preserves_xpath_mode(self):
        args = self.direct_args("update", ref=["e15"], browser="edge")
        captured = []
        def cli(_args, *command, **_):
            if command[:2] == ("web", "selector"):
                captured.append(command)
                path = Path(command[command.index("--output") + 1])
                path.write_text(json.dumps(dict(self.bundle, locator_mode="xpath")), encoding="utf-8")
            return {}
        with patch.object(store, "current_project", return_value={}), \
             patch.object(store, "editor_session", return_value=dict(has_unsaved_changes=False)), \
             patch.object(store, "verify_open_directory"), patch.object(store, "cli_call", side_effect=cli), \
             patch.object(store, "native", side_effect=[{}, dict(result=[dict(success=True, name="old", xpath=self.bundle["xpath_segments"])])]):
            report = store.direct_operation(args)
        command = captured[0]
        self.assertEqual(command[command.index("--locator-mode") + 1], "xpath")
        self.assertEqual(command[command.index("--name") + 1], "old")
        self.assertEqual(command[command.index("--browser") + 1], "edge")
        self.assertTrue(report["persisted_verified"])

    def test_backup_retention_keeps_only_five_latest_originals_and_ignores_other_files(self):
        backups = []
        for number in range(8):
            original = self.original + ("\n<!-- %d -->" % number).encode()
            backup = store.save_backup(self.args, self.app, original)
            backups.append((backup, original))
            store.prune_backups(backup)
        directory = backups[-1][0].parent
        self.assertEqual(set(directory.glob("*.selectorsV2.backup.xml")), {p for p, _ in backups[-5:]})
        for path, original in backups[-5:]:
            self.assertEqual(path.read_bytes(), original)
        unrelated = directory / "user.xml"
        unrelated.write_bytes(b"keep")
        store.prune_backups(backups[-1][0])
        self.assertEqual(unrelated.read_bytes(), b"keep")

    def test_backup_retention_is_scoped_to_the_actual_application_directory(self):
        other = self.root / "another-app"
        other.mkdir()
        prior = store.save_backup(self.args, other, b"other application")
        for number in range(8):
            backup = store.save_backup(self.args, self.app, self.original)
            store.prune_backups(backup)
        self.assertEqual(prior.read_bytes(), b"other application")
        self.assertNotEqual(prior.parent, backup.parent)

    def test_backup_limit_also_applies_when_reload_fails_and_receipts_keep_the_outcome(self):
        for number in range(8):
            self.args.out = str(self.root / ("failure-%d.json" % number))
            with patch.object(store, "editor_session", return_value=dict(has_unsaved_changes=False)), \
                 patch.object(store, "verify_open_directory"), \
                 patch.object(store, "native", side_effect=RuntimeError("reload timeout")):
                with self.assertRaisesRegex(RuntimeError, "reload timeout"):
                    store.apply_transaction(self.args, lambda original: (original + b"\n", dict(name="old")))
            report = json.loads(Path(self.args.out).read_text("utf-8"))
            self.assertTrue(report["applied"])
            self.assertFalse(report["ok"])
            self.assertEqual(report["phase"], "reload")
        self.assertEqual(len(list(Path(report["backup"]).parent.glob("*.selectorsV2.backup.xml"))), 5)
        self.assertTrue(Path(report["backup"]).is_file())

    def test_receipt_reservation_failure_does_not_overwrite_it_or_skip_backup_retention(self):
        out = Path(self.args.out)
        out.write_bytes(b"existing receipt")
        for number in range(8):
            with patch.object(store, "editor_session", return_value=None):
                with self.assertRaises(FileExistsError):
                    store.apply_transaction(self.args, lambda original: (original + b"\n", dict(name="old")))
        self.assertEqual(out.read_bytes(), b"existing receipt")
        self.assertEqual(self.file.read_bytes(), self.original)
        self.assertEqual(len(list(Path(self.args.backup_root).glob("*/*.selectorsV2.backup.xml"))), 5)


if __name__ == "__main__": unittest.main()
