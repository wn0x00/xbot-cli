"""离线验证 CLI 内置的指令入口模板；不连接客户端。"""

import unittest

from pathlib import Path
import types
import sys
from unittest.mock import patch

template_path = Path(__file__).resolve().parents[2] / "src/studio/activity_entry.py"
source = template_path.read_text(encoding="utf-8")
activity_module = types.ModuleType("activity_example")
activity_module.__file__ = "xbot_extensions/activity_example.py"
activity_module.__package__ = "activity_fixture"
xbot = types.ModuleType("xbot")
xbot.print = print
xbot.sleep = lambda _: None
fixture = types.ModuleType("activity_fixture")
package = types.ModuleType("activity_fixture.package")
package.variables = types.ModuleType("variables")
fixture.package = package
with patch.dict(sys.modules, {"xbot": xbot, "activity_fixture": fixture,
                              "activity_fixture.package": package}):
    exec(compile(source, str(template_path), "exec"), activity_module.__dict__)


class NormalizeTextTests(unittest.TestCase):
    def test_normal_and_empty_text(self):
        for text, expected in [(" 示例 ", "示例"), ("", ""), (" \t\n", ""), ("甲 乙", "甲 乙")]:
            with self.subTest(text=text):
                self.assertEqual(activity_module.business_function(text), expected)

    def test_invalid_values_are_rejected(self):
        for text in (None, False, 0, [], {}):
            with self.subTest(text=text):
                with self.assertRaisesRegex(ValueError, "文本必须为字符串"):
                    activity_module.business_function(text)

    def test_main_writes_out_on_same_args(self):
        args = {"text": " 示例 ", "caller_context": {"keep": True}}
        alias = args
        caller_context = args["caller_context"]
        self.assertIsNone(activity_module.main(args))
        self.assertIs(args["caller_context"], caller_context)
        self.assertEqual(alias["result"], "示例")
        self.assertEqual(args["text"], " 示例 ")

    def test_main_consumes_caller_value(self):
        for text in ("", " 甲 ", "乙"):
            args = {"text": text}
            activity_module.main(args)
            self.assertEqual(args["result"], text.strip())

    def test_missing_input_does_not_get_sample_default(self):
        args = {}
        with self.assertRaises(ValueError):
            activity_module.main(args)
        self.assertEqual(args, {})
        with self.assertRaises(ValueError):
            activity_module.main(None)

    def test_invalid_input_does_not_overwrite_existing_out(self):
        args = {"text": None, "result": "保留原结果"}
        with self.assertRaises(ValueError):
            activity_module.main(args)
        self.assertEqual(args, {"text": None, "result": "保留原结果"})

    def test_main_calls_the_same_business_function(self):
        from unittest.mock import patch

        args = {"text": "调用方输入"}
        with patch.object(activity_module, "business_function", return_value="已核验输出") as business:
            activity_module.main(args)
        business.assert_called_once_with("调用方输入")
        self.assertEqual(args["result"], "已核验输出")

    def test_development_test_exits_before_main_can_repeat_the_business_call(self):
        from unittest.mock import patch

        args = {"text": "正式参数"}
        with patch.object(activity_module, "__file__", "development/activity_example.py"), \
             patch.object(activity_module, "business_function", return_value="示例结果") as business, \
             patch.object(activity_module, "exit", side_effect=SystemExit, create=True), \
             patch.object(activity_module, "print"):
            with self.assertRaises(SystemExit):
                activity_module.main(args)
        business.assert_called_once_with("示例")
        self.assertEqual(args, {"text": "正式参数"})


if __name__ == "__main__":
    unittest.main()
