# 影刀公共 Flow 指令 → xbot Python 调用对应清单

来源完整目录共 **416 项、42 组**；以下按来源顺序一项一行，未按 function 去重。

这是调用方法对照文档。SDK 签名来自当前客户端公开源码、`code.activities.xml`、随客户端 SDK 文档及只读 API 查询；没有执行网页 JavaScript，也没有运行表中业务操作。接口存在不代表原指令所有模式、输入输出对象与错误行为已自动等价，差异在每项备注中列出。

## 查阅与迁移

本参考供开发与维护共用，由 CLI 内置，通过 `xbot-cli guide flow-mapping` 离线读取，不展开到 Skills。资料核对于 2026-12-01，SDK 来源为影刀 6.4.14；迁移时以目标客户端实际公开签名为准。

1. 按原可视化指令 `name`（如 `web.get`）、function（如 `xbot_visual.web.get`）或中文标题检索；也可从 [分组索引](#分组索引) 定位。先读 [阅读约定](#阅读约定) 和 [对象方法的上下文](#对象方法的上下文)，再查看受影响条目，不必通读全表。
2. 对照原模式、输入表达式、对象来源、In/Out、默认值、单位和异常/超时语义，阅读该行差异及签名链接。`**options` 是需要展开核实的占位，不直接透传原指令参数字典。
3. 标为 Python 组合或 SDK 分支的条目需实现相应编排；标为生成期或待补接口的条目，保留原指令或继续核对正式接口，不猜造方法名。维护任务只替换本次涉及的调用。
4. 写入 Code 后从原入口核验真实输入、输出、业务效果和失败行为；对照表及签名证据不代替业务等价验收。

## 阅读约定

- **SDK**：已有公开 xbot 方法；**SDK分支**：按原选项选一个或多个对应方法；**SDK+Python / SDK+HTTP**：需循环、判断、超时或协议编排；**Python / Python组合**：Python 语法、标准库或明确注明的第三方依赖；**应用资源**：应用包公开资源接口；**生成期**：设计器代码生成入口；**待补接口**：未核对到公开等价接口。
- 表中代码为调用形态。`**options` 必须替换为该接口支持的具名参数（完整签名见附录），不能把原指令全部参数字典直接转发。`...` 表示需填入实际业务代码；备选调用按模式选择，不是全部顺序执行。
- 原 function 未定义显示 `—（未定义）`，原值为空字符串显示 `""`。两者均保留，不能凭空生成 `xbot.workflow.*` 等方法。In/Out 是原目录定义数量。
- 仅使用已核对的公开接口。参数名称、大小写、单位、负索引、输出对象字段和取消/超时行为仍以该条备注及实际 SDK 签名为准。标注“待补接口”只表示本次证据未确认，不能据此断言所有版本都不存在。

## 示例 xbot_visual.web.get 的转换写法

```python
import xbot

# 获取 Chrome 当前选中的网页
web_page = xbot.web.get_active(mode="chrome")

# 获取网址匹配的已打开网页
web_page = xbot.web.get(url="https://example.com/", mode="chrome")

# 获取标题匹配的已打开网页
web_page = xbot.web.get(title="页面标题", mode="chrome")
```

## 对象方法的上下文

```python
import xbot
from . import package

web_page = xbot.web.get_active(mode="chrome")
web_element = web_page.find(package.selector("网页元素名"))
web_element.click(simulative=True)

window = xbot.win32.get(title="窗口标题")
win_element = window.find(package.selector("窗口元素名"))

workbook = xbot.excel.open(file_name=r"C:\data\report.xlsx", kind="office")
sheet = workbook.get_sheet_by_name("Sheet1")
excel_range = sheet.range("A1:C10")

document = xbot.word.open(file_name=r"C:\data\report.docx", kind="office")
selection = document.get_selection()

engine = xbot.ai.ShadowBot()
image = xbot.ai.XbotImage.from_disk(r"C:\data\image.png")
```

`session` 是原设备对应的真实手机会话，`mobile_element` 来自该会话；`sap_element` 是原 SAP 控件，普通 UIA 元素不能代替。`db` 来自 `xbot.ado.Database()` 并已 open，`ftp` 来自 `xbot.ftp.connect(...)`。不要把 `xbot.web.WebElement.click(...)` 这种类限定名当静态方法直接运行。

OCR 有两套公开入口：`xbot.ocr.*` 使用 `image_source/path/url/window` 并返回规范化列表；提供方 `engine.*` 接受 `XbotImage`，支持该提供方自己的选项。`XbotImage` 区域为 `(left, top, width, height)`，便捷入口 `region` 为 `(x1, y1, x2, y2)`，不能原样混传。

对话框便捷接口采集输入时通常返回 `DialogResult | None`；确认 `pressed_button` 后再读取 `value/selected/begin_date/end_date/values`。`message/workbook` 返回按钮文本，旧 `xbot.app.dialog.show_confirm` 返回 bool。

## 两个组合写法

清单中的 `wait_until`、`empty_directory` 是下面明确给出的本地辅助函数，不是 SDK 方法。示例为普通文件系统操作；回收站、链接/联接点、覆盖与返回值按原指令选项适配。`timeout` 应为非负秒数或 None，`interval` 应为正数。

```python
from pathlib import Path
import shutil
import time
import xbot

def wait_until(condition, timeout=20, interval=0.5):
    deadline = None if timeout is None else time.monotonic() + timeout
    while not condition():
        remaining = float("inf") if deadline is None else deadline - time.monotonic()
        if remaining <= 0:
            raise TimeoutError("等待条件超时")
        xbot.sleep(min(interval, remaining))

def empty_directory(folder):
    for child in Path(folder).iterdir():
        if child.is_dir() and not child.is_symlink():
            shutil.rmtree(child)
        else:
            child.unlink()
```

## 完整度与迁移方式

| 方式 | 项数 |
| --- | ---: |
| Python | 94 |
| SDK+Python | 19 |
| Python组合 | 4 |
| SDK | 195 |
| 待补接口 | 13 |
| 应用资源 | 4 |
| SDK分支 | 83 |
| SDK+HTTP | 3 |
| 生成期 | 1 |
| **合计** | **416** |

已校验：416 个原始 name 全部覆盖；没有重复或漏项；每个列入的 SDK 目标均有当前源码、随客户端公开文档或 API 索引证据。尚未运行逐项业务验收。

## 分组索引

| 分组 | 项数 | 分组 | 项数 |
| --- | ---: | --- | ---: |
| [01. 资产](#group-01) | 1 | [02. Base64](#group-02) | 2 |
| [03. 剪贴板](#group-03) | 4 | [04. CSV](#group-04) | 2 |
| [05. 数据库](#group-05) | 4 | [06. 日期时间](#group-06) | 8 |
| [07. 对话框](#group-07) | 11 | [08. 字典](#group-08) | 6 |
| [09. 文件夹](#group-09) | 13 | [10. 邮件](#group-10) | 2 |
| [11. Excel](#group-11) | 44 | [12. 文件](#group-12) | 9 |
| [13. FTP](#group-13) | 12 | [14. 图像定位](#group-14) | 4 |
| [15. JSON](#group-15) | 2 | [16. 列表](#group-16) | 15 |
| [17. 手机连接](#group-17) | 3 | [18. 手机元素](#group-18) | 11 |
| [19. 手机会话](#group-19) | 18 | [20. 自然语言处理](#group-20) | 4 |
| [21. OCR](#group-21) | 17 | [22. PDF](#group-22) | 5 |
| [23. 流程与模块](#group-23) | 7 | [24. 编程与异常](#group-24) | 17 |
| [25. 运行时数据表格](#group-25) | 14 | [26. 锁屏与解锁](#group-26) | 3 |
| [27. 应用资源文件](#group-27) | 4 | [28. SAP](#group-28) | 11 |
| [29. 操作系统与输入法](#group-29) | 11 | [30. 文本](#group-30) | 12 |
| [31. 浏览器获取与配置](#group-31) | 12 | [32. 网页对象](#group-32) | 15 |
| [33. 网页元素](#group-33) | 21 | [34. HTTP 与验证码](#group-34) | 10 |
| [35. 鼠标键盘](#group-35) | 9 | [36. Windows 元素](#group-36) | 17 |
| [37. Windows 窗口](#group-37) | 12 | [38. Word](#group-38) | 15 |
| [39. 条件与循环](#group-39) | 14 | [40. 压缩解压](#group-40) | 2 |
| [41. AI、魔法指令与工作流](#group-41) | 9 | [42. 工作队列](#group-42) | 4 |

## 416 项逐一对应

<a id="group-01"></a>

### 01. 资产（1 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 1 | 获取资产<br>`asset.get_asset` | `xbot_visual.asset.get_asset` | `xbot.asset.get_asset(asset_type, asset_name, **options)` | 4 / 3 | **SDK**。使用原资产类型、名称和加密标志。 保持平台凭据/资产作用域，不保存为明文默认值。<br>签名：[1](#api-81) |

<a id="group-02"></a>

### 02. Base64（2 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 2 | Base64编码<br>`base64.encode` | `xbot_visual.base64.encode` | `base64.b64encode(data).decode("ascii")` | 2 / 1 | **Python**。保持文本/文件输入、换行及输出str/bytes。 |
| 3 | Base64解码<br>`base64.decode` | `xbot_visual.base64.decode` | `base64.b64decode(text)` | 2 / 1 | **Python**。保持校验、错误、编码与二进制输出。 |

<a id="group-03"></a>

### 03. 剪贴板（4 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 4 | 获取剪切板文本<br>`clipboard.get_text` | `xbot_visual.win32.clipboard_get_text` | `text = xbot.clipboard.get_text()` | 0 / 1 | **SDK**。<br>签名：[1](#api-84) |
| 5 | 设置剪切板内容<br>`clipboard.set_text` | `xbot_visual.win32.clipboard_set_text` | `xbot.clipboard.set_text(value)` | 1 / 0 | **SDK**。<br>签名：[1](#api-86) |
| 6 | 清空剪切板<br>`clipboard.clear` | `xbot_visual.win32.clipboard_clear` | `xbot.clipboard.clear()` | 0 / 0 | **SDK**。<br>签名：[1](#api-83) |
| 7 | 将文件添加到剪切板<br>`clipboard.set_file` | `xbot_visual.win32.clipboard_set_file` | `xbot.clipboard.set_file(file_paths)` | 1 / 0 | **SDK**。set_file 传已有绝对路径列表；不与剪贴板文本混用。<br>签名：[1](#api-85) |

<a id="group-04"></a>

### 04. CSV（2 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 8 | 读取CSV数据<br>`csv.read` | `xbot_visual.csv.read` | `list(csv.reader(file, **options))` | 4 / 1 | **Python**。保持编码/BOM、分隔符、引号、首行、换行与二维列表结构。 |
| 9 | 数据写入CSV<br>`csv.write` | `xbot_visual.csv.write` | `csv.writer(file, **options).writerows(rows)` | 4 / 0 | **Python**。保持追加/覆盖、编码、换行和空值类型。 |

<a id="group-05"></a>

### 05. 数据库（4 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 10 | 连接数据库<br>`database.connect` | `xbot_visual.database.connect` | `db = xbot.ado.Database(engine_kind="ODBC")`<br>`db.open(conn_str)` | 1 / 1 | **SDK**。必须先构造连接再 open；当前索引仅声明 Windows ODBC。<br>签名：[1](#api-6) [2](#api-10) |
| 11 | 关闭数据库<br>`database.close` | `xbot_visual.database.close` | `db.close()` | 1 / 0 | **SDK**。关闭原连接。 不改变提交/回滚和异常清理范围。<br>签名：[1](#api-7) |
| 12 | 执行SQL语句<br>`database.exec` | `xbot_visual.database.exec` | `db.exec(sql, **options)` | 6 / 1 | **SDK**。在原连接执行SQL。 保持参数绑定、事务、影响行数与数据集返回结构。<br>签名：[1](#api-8) |
| 13 | 数据库批量插入数据<br>`database.batch_insert` | `xbot_visual.database.batch_insert` | `db.exec_many(sql, data)` | 5 / 0 | **SDK**。参数化批量执行；原输入为连接字符串时先建连，结束后关闭；保留事务、参数占位符和二维数据。<br>签名：[1](#api-9) |

<a id="group-06"></a>

### 06. 日期时间（8 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 14 | 获取当前日期时间<br>`datetime.now` | `xbot_visual.datetime.now` | `datetime.datetime.now(tz)` | 0 / 1 | **Python**。不要从本地时间改为UTC；保持日期/时间类型。 |
| 15 | 获取时间间隔<br>`datetime.difference` | `xbot_visual.datetime.difference` | `(end_time - start_time).total_seconds()` | 3 / 1 | **Python**。示例返回秒差；其他单位、方向和取整按原设置转换；保留负值、小数、日历月/年差与时区。 |
| 16 | 增加/减少时间<br>`datetime.add` | `xbot_visual.datetime.add` | `value + datetime.timedelta(**duration)` | 5 / 2 | **Python**。timedelta 只处理固定时长；年/月需日历偏移（如 dateutil.relativedelta，第三方依赖）。月底、闰年和夏令时不能用固定30天或365天冒充。 |
| 17 | 转换到日期时间<br>`datetime.from_string` | `xbot_visual.datetime.from_string` | `datetime.datetime.strptime(text, format_string)` | 3 / 1 | **Python**。保持自动格式、时区、无效日期和异常。 |
| 18 | 日期时间转换为文本<br>`datetime.to_string` | `xbot_visual.datetime.to_string` | `value.strftime(format_string)` | 2 / 1 | **Python**。原平台格式符与Python格式符先显式对照。 |
| 19 | 获取时间详细信息<br>`datetime.get_parts` | `xbot_visual.datetime.get_parts` | `(value.year, value.month, value.day, value.hour, value.minute, value.second)` | 1 / 1 | **Python**。星期起点、周序号及毫秒单独换算。 |
| 20 | 日期时间转换为时间戳<br>`datetime.to_timestamp` | `xbot_visual.datetime.to_timestamp` | `value.timestamp()` | 2 / 1 | **Python**。保持整浮数、秒/毫秒、截断/取整规则。 |
| 21 | 时间戳转换为日期时间<br>`datetime.from_timestamp` | `xbot_visual.datetime.from_timestamp` | `datetime.datetime.fromtimestamp(seconds, tz)` | 3 / 2 | **Python**。保持本地/UTC、精度和边界。 |

<a id="group-07"></a>

### 07. 对话框（11 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 22 | 打开消息对话框<br>`dialog.show_alert` | `xbot_visual.dialog.show_alert` | `xbot.dialog.message(title, message)` | 2 / 0 | **SDK**。单个确定按钮；返回值为按钮文本，原无输出时忽略。<br>签名：[1](#api-111) |
| 23 | 打开确认对话框<br>`dialog.show_confirm` | `xbot_visual.dialog.show_confirm` | `confirmed = xbot.app.dialog.show_confirm(message, title)` | 2 / 1 | **SDK**。返回 bool；也可比较 xbot.dialog.message(title, message, buttons="确定\|取消") 的返回按钮文本。<br>签名：[1](#api-72) |
| 24 | 打开信息对话框<br>`dialog.show_custom_message_box` | `xbot_visual.dialog.show_message_box` | `button = xbot.dialog.message(title, message, **options)` | 6 / 1 | **SDK**。按钮用中文组合；原 button/default_button/timeout 枚举需转换。<br>签名：[1](#api-111) |
| 25 | 打开自定义对话框<br>`dialog.show_custom_dialog` | `xbot_visual.dialog.show_custom_dialog` | `result = xbot.dialog.custom(settings, **options)` | 8 / 1 | **SDK**。返回 DialogResult 或 None；确认 pressed_button 后由 values 读取 VariableName 字段。<br>签名：[1](#api-108) |
| 26 | 打开数据表格对话框<br>`dialog.show_workbook_dialog` | `xbot_visual.dialog.show_workbook_dialog` | `button = xbot.dialog.workbook(title, message)` | 2 / 1 | **SDK**。返回按钮文本。<br>签名：[1](#api-116) |
| 27 | 打开输入对话框<br>`dialog.show_input_dialog` | `xbot_visual.dialog.show_input_dialog` | `result = xbot.dialog.input(title, label, **options)` | 5 / 1 | **SDK**。原 typestr 改为 type；确认提交后读取 result.value；取消和 None 要保留。<br>签名：[1](#api-110) |
| 28 | 打开日期时间对话框<br>`dialog.show_datetime_dialog` | `xbot_visual.dialog.show_datetime_dialog` | `result = xbot.dialog.date_time(title, label, **options)` | 7 / 1 | **SDK**。原 formatstr 改为 format；确认后读取 begin_date/end_date，保留范围模式。<br>签名：[1](#api-109) |
| 29 | 打开选择对话框<br>`dialog.show_select_dialog` | `xbot_visual.dialog.show_select_dialog` | `result = xbot.dialog.select(title, label, **options)` | 7 / 1 | **SDK**。确认后读取 result.selected；保留单选/多选和默认项。<br>签名：[1](#api-113) |
| 30 | 打开选择文件对话框<br>`dialog.show_select_file_dialog` | `xbot_visual.dialog.show_select_file_dialog` | `result = xbot.dialog.select_file(title, **options)` | 5 / 1 | **SDK**。确认 pressed_button=="打开" 后读取 result.get("file")；保留多选、过滤和存在检查。<br>签名：[1](#api-114) |
| 31 | 打开选择文件夹对话框<br>`dialog.show_select_folder_dialog` | `xbot_visual.dialog.show_select_folder_dialog` | `result = xbot.dialog.select_folder(title, **options)` | 2 / 1 | **SDK**。确认 pressed_button=="确定" 后读取 result.get("folder")。<br>签名：[1](#api-115) |
| 32 | 消息通知<br>`dialog.show_notifycation` | `xbot_visual.dialog.show_notifycation` | `xbot.dialog.notify(operation_kind="show", message=message, **options)` | 5 / 0 | **SDK**。关闭用 operation_kind="close"；rightbottom 等旧位置枚举按新接口转换。<br>签名：[1](#api-112) |

<a id="group-08"></a>

### 08. 字典（6 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 33 | 新建字典<br>`dictionary.create` | `xbot_visual.dictionary.create` | `mapping = {}` | 0 / 1 | **Python**。不改变重复键覆盖、键类型和对象引用。 |
| 34 | 设置键值对<br>`dictionary.set` | `xbot_visual.dictionary.set` | `mapping[key] = value` | 3 / 0 | **Python**。保持原地修改及返回约定。 |
| 35 | 获取键值<br>`dictionary.get_value` | `xbot_visual.dictionary.get_value` | `mapping[key]` | 4 / 1 | **Python**。不能用get掩盖原有KeyError。 |
| 36 | 获取字典键名列表<br>`dictionary.get_keys` | `xbot_visual.dictionary.get_keys` | `list(mapping.keys())` | 1 / 1 | **Python**。不要将可迭代视图冒充列表。 |
| 37 | 获取字典值列表<br>`dictionary.get_values` | `xbot_visual.dictionary.get_values` | `list(mapping.values())` | 1 / 1 | **Python**。保持值类型及顺序。 |
| 38 | 删除字典键值对<br>`dictionary.pop` | `xbot_visual.dictionary.pop` | `mapping.pop(key)` | 2 / 0 | **Python**。保持原地删除、返回值和缺失键异常。 |

<a id="group-09"></a>

### 09. 文件夹（13 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 39 | IF 文件夹存在<br>`dir.if_exist` | `xbot_visual.dir.if_exist` | `Path(path).is_dir()` | 2 / 0 | **Python**。目录存在不同于任意路径存在。 |
| 40 | 创建文件夹<br>`dir.make` | `xbot_visual.dir.make` | `new_dir = Path(parent) / name; new_dir.mkdir(**options)` | 1 / 0 | **Python**。递归、已存在、输出路径格式不变。 |
| 41 | 创建文件夹<br>`dir.makedir` | `xbot_visual.dir.makedir` | `Path(path).mkdir(**options)` | 2 / 1 | **Python**。保持权限错误、同名文件错误和返回值。 |
| 42 | 删除文件夹<br>`dir.remove` | `xbot_visual.dir.remove` | `shutil.rmtree(path)` | 1 / 0 | **Python**。示例为永久删除；原配置为回收站时使用 send2trash.send2trash(path)（第三方依赖）。shutil.rmtree是永久删除，不能无条件替换回收站删除。 |
| 43 | 获取文件列表<br>`dir.find_files` | `xbot_visual.dir.find_files` | `[str(p) for p in Path(folder).glob(pattern) if p.is_file()]` | 7 / 1 | **Python**。示例为单层通配符，递归用 rglob；正则筛选与排序另按原选项实现。保留隐藏文件、扩展名大小写、数量及全路径输出。 |
| 44 | 获取文件夹列表<br>`dir.find_subdirs` | `xbot_visual.dir.find_subdirs` | `[str(p) for p in Path(folder).glob(pattern) if p.is_dir()]` | 3 / 1 | **Python**。示例为单层通配符，递归用 rglob；正则筛选与排序另按原选项实现。不能默认rglob全部层级。 |
| 45 | 获取选中文件(夹)列表<br>`dir.selected_dirs_or_files` | `xbot_visual.dir.selected_dirs_or_files` | —；未确认公开等价接口 | 1 / 1 | **待补接口**。获取的是资源管理器当前选中文件/目录；未核对到公开 xbot 接口。Windows Shell/COM 可作另行实现，文件选择对话框不等价。 |
| 46 | 打开文件夹<br>`dir.open` | `xbot_visual.dir.open` | `os.startfile(path)` | 1 / 0 | **Python**。保持原浏览方式与不存在路径错误。 |
| 47 | 清空文件夹<br>`dir.empty` | `xbot_visual.dir.empty` | `empty_directory(folder)` | 1 / 0 | **Python**。示例为永久删除；原配置为回收站时使用 send2trash.send2trash(path)（第三方依赖）。隐藏项、子目录、回收站和链接边界保留。 |
| 48 | 拷贝文件夹<br>`dir.copy` | `xbot_visual.dir.copy` | `shutil.copytree(source, destination, **options)` | 3 / 1 | **Python**。保持递归、链接和目标路径层级。 |
| 49 | 移动文件夹<br>`dir.move` | `xbot_visual.dir.move` | `shutil.move(source, destination)` | 2 / 1 | **Python**。验证最终绝对路径，不能以删除目标代替未授权覆盖。 |
| 50 | 获取系统文件夹路径<br>`dir.get_special_dir` | `xbot_visual.dir.get_special_dir` | `xbot.system_utils.get_known_folder_path(folder_guid)`<br>`tempfile.gettempdir()` | 1 / 1 | **SDK+Python**。特殊目录先将 DesktopDirectory/Downloads 等原枚举映射到 Windows Known Folder GUID；不能把枚举名直接当 uuidstr。TEMP 用标准库 tempfile.gettempdir()。<br>签名：[1](#api-259) |
| 51 | 文件夹重命名<br>`dir.rename` | `xbot_visual.dir.rename` | `Path(source).rename(destination)` | 2 / 1 | **Python**。Windows上目标存在语义不同，不能偷换覆盖策略。 |

<a id="group-10"></a>

### 10. 邮件（2 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 52 | 发送邮件<br>`email.send_email` | `xbot_visual.email.send_email` | `message = email.message.EmailMessage()`<br>`smtp.send_message(message)` | 16 / 0 | **Python组合**。未核对到公开 xbot 发送方法；用 smtplib.SMTP/SMTP_SSL 建连、认证并构造完整 MIME、附件、To/Cc/Bcc 和发件名；TLS、OAuth 与部分拒收按原配置实现。 |
| 53 | 获取邮件<br>`email.retrieve_email` | `xbot_visual.email.retrieve_email` | `xbot.utility.retrieve_mails(address, port, use_ssl, username, authcode, **options)` | 17 / 1 | **SDK**。按原IMAP/POP、文件夹、筛选与附件目录读取。 保持未读/已读副作用、数量、顺序和Mail对象结构。<br>签名：[1](#api-262) |

<a id="group-11"></a>

### 11. Excel（44 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 54 | 打开/新建Excel<br>`excel.launch` | `xbot_visual.excel.launch` | `xbot.excel.create(**options)`<br>`xbot.excel.open(file_name, **options)` | 9 / 1 | **SDK分支**。按launch_way选择create/open；driver_way→kind，isvisible→visible，ignoreformula→ignore_formula。 保持auto_check/openpyxl/office/wps、密码、链接更新、初始文件与返回workbook。<br>签名：[1](#api-175) [2](#api-178) |
| 55 | 获取当前激活的Excel对象<br>`excel.get_active_workbook` | `xbot_visual.excel.get_active_workbook` | `xbot.excel.get_active_workbook()` | 0 / 1 | **SDK**。取得原活动工作簿。 不新建工作簿冒充活动对象；保持未打开时的异常。<br>签名：[1](#api-176) |
| 56 | 保存/另存Excel<br>`excel.save` | `xbot_visual.excel.save` | `workbook.save()`<br>`workbook.save_as(filename)` | 5 / 0 | **SDK分支**。save/saveas 二选一；不要保存后自动关闭。<br>签名：[1](#api-133) [2](#api-134) |
| 57 | 关闭Excel<br>`excel.close` | `xbot_visual.excel.close` | `workbook.close(**options)`<br>`xbot.excel.kill_excel_process(close_process, kill_task)` | 7 / 0 | **SDK+Python**。按原保存策略先 save/save_as 再 close；全部进程关闭模式才考虑 kill_excel_process，原非强杀/逐文档保存行为不可自动换成强杀。<br>签名：[1](#api-119) [2](#api-133) [3](#api-134) [4](#api-177) |
| 58 | 激活Sheet页<br>`excel.active` | `xbot_visual.excel.active` | `workbook.active_sheet_by_name(name)`<br>`workbook.active_sheet_by_index(index)` | 3 / 0 | **SDK分支**。按原name/index模式激活工作表。 保持工作簿身份、索引基准与找不到时行为。<br>签名：[1](#api-118) [2](#api-117) |
| 59 | 添加Sheet页<br>`excel.create_sheet` | `xbot_visual.excel.create_sheet` | `workbook.create_sheet(name, create_way)` | 3 / 0 | **SDK**。先定位原工作簿/工作表/区域接收对象；保持驱动、可见性、行列基准、文本列、覆盖/追加和数据形状，不能将类方法作静态函数调用。<br>签名：[1](#api-123) |
| 60 | 删除Excel行<br>`excel.remove_row` | `xbot_visual.excel.remove_row` | `sheet.remove_row(row_num)` | 3 / 0 | **SDK**。先定位原工作簿/工作表/区域接收对象；保持驱动、可见性、行列基准、文本列、覆盖/追加和数据形状，不能将类方法作静态函数调用。<br>签名：[1](#api-168) |
| 61 | 删除所有行<br>`excel.remove_all_rows` | `xbot_visual.excel.remove_all_rows` | `sheet.clear()` | 2 / 0 | **SDK**。公开 clear 为清空表内容的候选；原“删除所有行”若还改变格式/行高/对象或行结构，需核对驱动效果，不能宣称单个 remove_row 等价。<br>签名：[1](#api-142) |
| 62 | 读取Excel总行数<br>`excel.get_row_count` | `xbot_visual.excel.get_row_count` | `sheet.get_row_count()` | 2 / 1 | **SDK**。先定位原工作簿/工作表/区域接收对象；保持驱动、可见性、行列基准、文本列、覆盖/追加和数据形状，不能将类方法作静态函数调用。<br>签名：[1](#api-158) |
| 63 | 写入内容至Excel工作表<br>`excel.write_data_to_workbook` | `xbot_visual.excel.write_data_to_workbook` | `sheet.set_range(row_num, col_name, values)`<br>`sheet.set_row(row_num, values, **options)`<br>`sheet.set_column(col_name, values, **options)`<br>`sheet.append_row(values, **options)`<br>`sheet.insert_row(row_num, values, **options)`<br>`sheet.append_column(values, **options)`<br>`sheet.insert_column(col_name, values, **options)` | 11 / 0 | **SDK分支**。原区域/行/列与追加/插入/覆盖二层分支，不能统一变为覆盖；行列基准、二维方向、空值按原配置。<br>签名：[1](#api-172) [2](#api-173) [3](#api-170) [4](#api-141) [5](#api-163) [6](#api-140) [7](#api-162) |
| 64 | 读取Excel内容<br>`excel.read_data_from_workbook` | `xbot_visual.excel.read_data_from_workbook` | `sheet.get_cell(row_num, col_name, **options)`<br>`sheet.get_row(row_num, **options)`<br>`sheet.get_column(col_name, **options)`<br>`sheet.get_range(begin_row, begin_col, end_row, end_col, **options)`<br>`sheet.get_used_range(**options)` | 17 / 1 | **SDK分支**。cell/row/column/range/used_range 分别对应；保留 using_text/text_cols、清空格、表头和原返回形状。<br>签名：[1](#api-148) [2](#api-157) [3](#api-149) [4](#api-156) [5](#api-159) |
| 65 | 循环Excel内容<br>`excel.loop_data_from_workbook` | `xbot_visual.excel.loop_data_from_workbook_with_return_item_location` | `for position, value in enumerate(sheet.get_used_range(**options), start=first_row): ...`<br>`sheet.get_row(row_num, **options)`<br>`sheet.get_column(col_name, **options)`<br>`sheet.get_range(begin_row, begin_col, end_row, end_col, **options)` | 16 / 3 | **SDK+Python**。示意取数后按行/列/区域循环；first_row 是实际起始行，保留表头、列名、负索引、文本读取和返回位置。<br>签名：[1](#api-159) [2](#api-157) [3](#api-149) [4](#api-156) |
| 66 | 运行Excel宏<br>`excel.execute_macro` | `xbot_visual.excel.execute_macro` | `workbook.execute_macro(macro)` | 2 / 0 | **SDK**。先定位原工作簿/工作表/区域接收对象；保持驱动、可见性、行列基准、文本列、覆盖/追加和数据形状，不能将类方法作静态函数调用。<br>签名：[1](#api-125) |
| 67 | 选中区域<br>`excel.select_range` | `xbot_visual.excel.select_range` | `sheet.select_range(begin_row_num, begin_column_name, end_row_num, end_column_name)` | 9 / 0 | **SDK**。先定位原工作簿/工作表/区域接收对象；保持驱动、可见性、行列基准、文本列、覆盖/追加和数据形状，不能将类方法作静态函数调用。<br>签名：[1](#api-169) |
| 68 | 获取Sheet页名称<br>`excel.get_sheet_name` | `xbot_visual.excel.get_sheet_name` | `sheet.get_name()`<br>`[item.get_name() for item in workbook.get_all_sheets()]` | 2 / 2 | **SDK+Python**。active_sheet 返回当前表名称；all_sheet 返回名称列表，不能将工作表对象列表直接当名称列表。<br>签名：[1](#api-155) [2](#api-128) |
| 69 | 删除Sheet页<br>`excel.delete_sheet` | `xbot_visual.excel.delete_sheet` | `workbook.delete_sheet(name)` | 2 / 0 | **SDK**。先定位原工作簿/工作表/区域接收对象；保持驱动、可见性、行列基准、文本列、覆盖/追加和数据形状，不能将类方法作静态函数调用。<br>签名：[1](#api-124) |
| 70 | 拷贝Sheet页<br>`excel.copy_sheet` | `xbot_visual.excel.copy_sheet` | `workbook.copy_sheet(sheet_name, new_sheet_name, is_cover)`<br>`workbook.copy_sheet_to_workbook(sheet_name, dest_workbook, new_sheet_name, is_cover)` | 6 / 0 | **SDK分支**。当前工作簿/另一个工作簿分支二选一；保留新名称与覆盖标志。<br>签名：[1](#api-120) [2](#api-121) |
| 71 | 获取第一个可用行<br>`excel.get_first_free_row` | `xbot_visual.excel.get_first_free_row` | `sheet.get_first_free_row()` | 2 / 1 | **SDK**。先定位原工作簿/工作表/区域接收对象；保持驱动、可见性、行列基准、文本列、覆盖/追加和数据形状，不能将类方法作静态函数调用。<br>签名：[1](#api-152) |
| 72 | 获取第一个可用列<br>`excel.get_first_free_column` | `xbot_visual.excel.get_first_free_column` | `sheet.get_first_free_column()` | 2 / 1 | **SDK**。先定位原工作簿/工作表/区域接收对象；保持驱动、可见性、行列基准、文本列、覆盖/追加和数据形状，不能将类方法作静态函数调用。<br>签名：[1](#api-150) |
| 73 | 获取最后一列<br>`excel.get_last_column` | `xbot_visual.excel.get_last_column` | `sheet.get_last_column()` | 2 / 1 | **SDK**。先定位原工作簿/工作表/区域接收对象；保持驱动、可见性、行列基准、文本列、覆盖/追加和数据形状，不能将类方法作静态函数调用。<br>签名：[1](#api-154) |
| 74 | 删除Excel列<br>`excel.remove_column` | `xbot_visual.excel.remove_column` | `sheet.remove_column(column_name)` | 3 / 0 | **SDK**。先定位原工作簿/工作表/区域接收对象；保持驱动、可见性、行列基准、文本列、覆盖/追加和数据形状，不能将类方法作静态函数调用。<br>签名：[1](#api-166) |
| 75 | 获取列上第一个可用行<br>`excel.get_first_free_row_on_column` | `xbot_visual.excel.get_first_free_row_on_column` | `sheet.get_first_free_row_on_column(column_name)` | 3 / 1 | **SDK**。先定位原工作簿/工作表/区域接收对象；保持驱动、可见性、行列基准、文本列、覆盖/追加和数据形状，不能将类方法作静态函数调用。<br>签名：[1](#api-153) |
| 76 | 获取行上第一个可用列<br>`excel.get_first_free_column_on_row` | `xbot_visual.excel.get_first_free_column_on_row` | `sheet.get_first_free_column_on_row(row_num)` | 3 / 1 | **SDK**。先定位原工作簿/工作表/区域接收对象；保持驱动、可见性、行列基准、文本列、覆盖/追加和数据形状，不能将类方法作静态函数调用。<br>签名：[1](#api-151) |
| 77 | 获取选中区域<br>`excel.get_selected_range` | `xbot_visual.excel.get_selected_range` | `workbook.get_selected_range()` | 1 / 4 | **SDK**。先定位原工作簿/工作表/区域接收对象；保持驱动、可见性、行列基准、文本列、覆盖/追加和数据形状，不能将类方法作静态函数调用。<br>签名：[1](#api-129) |
| 78 | 清空Excel内容<br>`excel.clear_range` | `xbot_visual.excel.clear_range` | `sheet.clear_range(begin_row, begin_col, end_row, end_col, **options)`<br>`sheet.clear_used_range(**options)` | 13 / 0 | **SDK分支**。原 used_range 对应专用方法；单元格/行/列先计算边界；清空时保留 all/content/format。<br>签名：[1](#api-143) [2](#api-144) |
| 79 | 拷贝Excel内容<br>`excel.copy_range` | `xbot_visual.excel.copy_range` | `sheet.copy_range(begin_row, begin_col, end_row, end_col, **options)`<br>`sheet.copy_used_range(**options)` | 12 / 0 | **SDK分支**。原 used_range 对应专用方法；单元格/行/列先计算边界；清空时保留 all/content/format。<br>签名：[1](#api-145) [2](#api-146) |
| 80 | 粘贴Excel内容<br>`excel.paste_range` | `xbot_visual.excel.paste_range` | `sheet.paste_range(row_num, column_name, **options)` | 5 / 0 | **SDK**。先定位原工作簿/工作表/区域接收对象；保持驱动、可见性、行列基准、文本列、覆盖/追加和数据形状，不能将类方法作静态函数调用。<br>签名：[1](#api-164) |
| 81 | 粘贴Excel内容<br>`excel.paste_range_ex` | `xbot_visual.excel.paste_range_ex` | `sheet.paste_range_ex(row_num, column_name, **options)` | 8 / 0 | **SDK**。先定位原工作簿/工作表/区域接收对象；保持驱动、可见性、行列基准、文本列、覆盖/追加和数据形状，不能将类方法作静态函数调用。<br>签名：[1](#api-165) |
| 82 | 删除重复行<br>`excel.remove_duplicate_row` | `xbot_visual.excel.remove_duplicate_row` | `sheet.remove_duplicate_row(column_name, **options)` | 5 / 0 | **SDK**。先定位原工作簿/工作表/区域接收对象；保持驱动、可见性、行列基准、文本列、覆盖/追加和数据形状，不能将类方法作静态函数调用。<br>签名：[1](#api-167) |
| 83 | 重命名Sheet页<br>`excel.rename_sheet` | `xbot_visual.excel.rename_sheet` | `workbook.rename_sheet(name, new_name)` | 3 / 0 | **SDK**。先定位原工作簿/工作表/区域接收对象；保持驱动、可见性、行列基准、文本列、覆盖/追加和数据形状，不能将类方法作静态函数调用。<br>签名：[1](#api-132) |
| 84 | 刷新Excel数据<br>`excel.refresh_data` | `xbot_visual.excel.refresh_data` | `workbook.refresh_data()` | 1 / 0 | **SDK**。先定位原工作簿/工作表/区域接收对象；保持驱动、可见性、行列基准、文本列、覆盖/追加和数据形状，不能将类方法作静态函数调用。<br>签名：[1](#api-130) |
| 85 | 插入空行<br>`excel.insert_row` | `xbot_visual.excel.insert_blank_row` | `sheet.insert_blank_row(row_num, **options)` | 4 / 0 | **SDK**。先定位原工作簿/工作表/区域接收对象；保持驱动、可见性、行列基准、文本列、覆盖/追加和数据形状，不能将类方法作静态函数调用。<br>签名：[1](#api-161) |
| 86 | 插入空列<br>`excel.insert_column` | `xbot_visual.excel.insert_blank_column` | `sheet.insert_blank_column(column_name, **options)` | 4 / 0 | **SDK**。先定位原工作簿/工作表/区域接收对象；保持驱动、可见性、行列基准、文本列、覆盖/追加和数据形状，不能将类方法作静态函数调用。<br>签名：[1](#api-160) |
| 87 | 设置格式<br>`excel.set_format` | `xbot_visual.excel.set_format` | `excel_range.set_format(setting)` | 9 / 0 | **SDK**。先定位原工作簿/工作表/区域接收对象；保持驱动、可见性、行列基准、文本列、覆盖/追加和数据形状，不能将类方法作静态函数调用。<br>签名：[1](#api-138) |
| 88 | 清空格式<br>`excel.clear_format` | `xbot_visual.excel.clear_fomat` | `excel_range.clear_format()` | 8 / 0 | **SDK**。保留原拼写入口，在原range对象清除格式。 不能清除单元格数据。<br>签名：[1](#api-136) |
| 89 | 设置行高<br>`excel.set_row_height` | `xbot_visual.excel.set_row_height` | `excel_range.set_row_height(mode, **options)` | 5 / 0 | **SDK**。先定位原工作簿/工作表/区域接收对象；保持驱动、可见性、行列基准、文本列、覆盖/追加和数据形状，不能将类方法作静态函数调用。<br>签名：[1](#api-139) |
| 90 | 设置列宽<br>`excel.set_column_width` | `xbot_visual.excel.set_column_width` | `excel_range.set_column_width(mode, **options)` | 5 / 0 | **SDK**。先定位原工作簿/工作表/区域接收对象；保持驱动、可见性、行列基准、文本列、覆盖/追加和数据形状，不能将类方法作静态函数调用。<br>签名：[1](#api-137) |
| 91 | 新建数据透视表<br>`excel.create_pivot_table` | `xbot_visual.excel.create_pivot_table` | `workbook.create_pivot_table(setting, source, **options)` | 3 / 0 | **SDK**。先定位原工作簿/工作表/区域接收对象；保持驱动、可见性、行列基准、文本列、覆盖/追加和数据形状，不能将类方法作静态函数调用。<br>签名：[1](#api-122) |
| 92 | 刷新数据透视表<br>`excel.refresh_pivot_table` | `xbot_visual.excel.refresh_pivot_table` | `workbook.refresh_pivot_table(name_or_index, **options)` | 3 / 0 | **SDK**。先定位原工作簿/工作表/区域接收对象；保持驱动、可见性、行列基准、文本列、覆盖/追加和数据形状，不能将类方法作静态函数调用。<br>签名：[1](#api-131) |
| 93 | 筛选数据透视表<br>`excel.filter_pivot_table` | `xbot_visual.excel.filter_pivot_table` | `workbook.filter_pivot_table(sheet_name, name_or_index, field_name, select_type, filter_value_list)` | 6 / 0 | **SDK**。先定位原工作簿/工作表/区域接收对象；保持驱动、可见性、行列基准、文本列、覆盖/追加和数据形状，不能将类方法作静态函数调用。<br>签名：[1](#api-127) |
| 94 | 新增数据验证<br>`excel.add_validation` | `xbot_visual.excel.add_validation` | `excel_range.add_validation(setting)` | 9 / 0 | **SDK**。先定位原工作簿/工作表/区域接收对象；保持驱动、可见性、行列基准、文本列、覆盖/追加和数据形状，不能将类方法作静态函数调用。<br>签名：[1](#api-135) |
| 95 | Excel排序<br>`excel.custom_sort` | `xbot_visual.excel.custom_sort` | `sheet.custom_sort(range, sort_setting)` | 13 / 0 | **SDK**。先定位原工作簿/工作表/区域接收对象；保持驱动、可见性、行列基准、文本列、覆盖/追加和数据形状，不能将类方法作静态函数调用。<br>签名：[1](#api-147) |
| 96 | 导出为PDF<br>`excel.export_to_pdf` | `xbot_visual.excel.export_to_pdf` | `workbook.export_to_pdf(pdf_name, **options)` | 5 / 0 | **SDK**。先定位原工作簿/工作表/区域接收对象；保持驱动、可见性、行列基准、文本列、覆盖/追加和数据形状，不能将类方法作静态函数调用。<br>签名：[1](#api-126) |
| 97 | 设置行列隐藏<br>`excel.set_hidden` | `xbot_visual.excel.set_hidden` | `sheet.set_row_hidden(row_num, **options)`<br>`sheet.set_column_hidden(column_name, **options)` | 6 / 0 | **SDK分支**。按原行/列模式和显隐值设置。 保留多行/多列范围、索引与不支持驱动错误。<br>签名：[1](#api-174) [2](#api-171) |

<a id="group-12"></a>

### 12. 文件（9 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 98 | IF 文件存在<br>`file.if_exist` | `xbot_visual.file.if_exist` | `Path(path).is_file()` | 2 / 0 | **Python**。空路径和目录不等于文件存在。 |
| 99 | 删除文件<br>`file.remove` | `xbot_visual.file.remove` | `Path(path).unlink()` | 1 / 0 | **Python**。示例为永久删除；原配置为回收站时使用 send2trash.send2trash(path)（第三方依赖）。不默认unlink；保持缺失文件行为。 |
| 100 | 读取文件<br>`file.read` | `xbot_visual.file.read` | `Path(path).read_text(encoding=encoding)` | 3 / 1 | **Python**。二进制改用 read_bytes()，按行改为文件迭代；保持编码、BOM、换行、空文件和输出类型。 |
| 101 | 写入文件<br>`file.write` | `xbot_visual.file.write` | `with open(path, mode, encoding=encoding) as file: file.write(content)` | 6 / 0 | **Python**。保持目录创建、换行、BOM和文件占用错误。 |
| 102 | 拷贝文件<br>`file.copy` | `xbot_visual.file.copy` | `shutil.copy2(source, destination)` | 3 / 1 | **Python**。保持元数据、目标目录、返回路径和同源同目标行为。 |
| 103 | 移动文件<br>`file.move` | `xbot_visual.file.move` | `shutil.move(source, destination)` | 3 / 1 | **Python**。覆盖、跨盘、同源同目标与返回路径需对照。 |
| 104 | 获取文件路径信息<br>`file.get_file_parts` | `xbot_visual.file.get_file_parts` | `(path.drive, str(path.parent), path.name, path.stem, path.suffix)` | 1 / 1 | **Python**。path = Path(value)；按原命名构造返回对象/字典，不能直接把元组当原属性对象。扩展名是否带点、多后缀、相对路径和目录尾斜线保留。 |
| 105 | 等待文件<br>`file.wait` | `xbot_visual.file.wait` | `wait_until(lambda: Path(path).is_file() == appear, timeout=timeout, interval=interval)` | 4 / 1 | **SDK+Python**。wait_until 是下文定义的本地组合函数；created→appear=True、deleted→False；is_wait=False 表示不限时则 timeout=None。原超时返回/报错规则仍按调用方适配。<br>签名：[1](#api-258) |
| 106 | 文件重命名<br>`file.rename` | `xbot_visual.file.rename` | `Path(source).rename(destination)` | 2 / 1 | **Python**。覆盖前核对同名源目标，不先删源。 |

<a id="group-13"></a>

### 13. FTP（12 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 107 | 建立FTP连接<br>`ftp.connection` | `xbot_visual.ftp.connection` | `xbot.ftp.connect(server_ip, user_name, **options)` | 10 / 1 | **SDK**。按原协议和认证参数连接。 保留端口、TLS/SFTP、被动模式与返回连接对象。<br>签名：[1](#api-190) |
| 108 | 断开FTP连接<br>`ftp.disconnection` | `xbot_visual.ftp.disconnection` | `ftp.unlogin()` | 1 / 0 | **SDK**。退出原FTP会话。 保留连接关闭异常。<br>签名：[1](#api-187) |
| 109 | 获取全部文件<br>`ftp.get_ftp_files` | `xbot_visual.ftp.get_ftp_files` | `ftp.get_ftp_files(**options)` | 1 / 1 | **SDK**。保留FTP/SFTP协议、TLS、端口、登录与远程根目录、递归和覆盖策略。<br>签名：[1](#api-185) |
| 110 | 切换工作路径<br>`ftp.change_workspace_path` | `xbot_visual.ftp.change_workspace_path` | `ftp.change_workspace_path(new_remote_path)` | 2 / 0 | **SDK**。保留FTP/SFTP协议、TLS、端口、登录与远程根目录、递归和覆盖策略。<br>签名：[1](#api-179) |
| 111 | 文件下载(ftp)<br>`ftp.download_files` | `xbot_visual.ftp.download_files` | `ftp.download_files(local_path, download_files, **options)` | 4 / 0 | **SDK**。保留FTP/SFTP协议、TLS、端口、登录与远程根目录、递归和覆盖策略。<br>签名：[1](#api-183) |
| 112 | 文件夹下载(ftp)<br>`ftp.download_folders` | `xbot_visual.ftp.download_folders` | `ftp.download_folders(local_path, remote_paths, **options)` | 4 / 0 | **SDK**。保留FTP/SFTP协议、TLS、端口、登录与远程根目录、递归和覆盖策略。<br>签名：[1](#api-184) |
| 113 | 文件上传(ftp)<br>`ftp.uoload_files` | `xbot_visual.ftp.upload_files` | `ftp.upload_files(local_files, **options)` | 4 / 0 | **SDK**。保留FTP/SFTP协议、TLS、端口、登录与远程根目录、递归和覆盖策略。<br>签名：[1](#api-188) |
| 114 | 文件夹上传(ftp)<br>`ftp.upload_folders` | `xbot_visual.ftp.upload_folders` | `ftp.upload_folders(local_folders, **options)` | 4 / 0 | **SDK**。保留FTP/SFTP协议、TLS、端口、登录与远程根目录、递归和覆盖策略。<br>签名：[1](#api-189) |
| 115 | 文件删除(ftp)<br>`ftp.delete_files` | `xbot_visual.ftp.delete_files` | `ftp.delete_file(remote_file)` | 2 / 0 | **SDK**。按原列表顺序与失败策略删除。 保留多项部分成功和远程路径。<br>签名：[1](#api-181) |
| 116 | 文件重命名(ftp)<br>`ftp.rename_file` | `xbot_visual.ftp.rename_file` | `ftp.rename_file(remote_file, new_name)` | 3 / 0 | **SDK**。保留FTP/SFTP协议、TLS、端口、登录与远程根目录、递归和覆盖策略。<br>签名：[1](#api-186) |
| 117 | 创建文件夹(ftp)<br>`ftp.creat_directory` | `xbot_visual.ftp.creat_directory` | `ftp.create_directory(new_remote_path)` | 2 / 0 | **SDK**。保留原拼写入口，对应创建远程目录。 递归和已存在行为不变。<br>签名：[1](#api-180) |
| 118 | 删除文件夹(ftp)<br>`ftp.delete_folder` | `xbot_visual.ftp.delete_folder` | `ftp.delete_folder(remote_path)` | 2 / 0 | **SDK**。保留FTP/SFTP协议、TLS、端口、登录与远程根目录、递归和覆盖策略。<br>签名：[1](#api-182) |

<a id="group-14"></a>

### 14. 图像定位（4 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 119 | 等待图像<br>`image.wait` | `xbot_visual.image.wait` | `xbot.win32.image.wait_appear(image_selectors, **options)`<br>`xbot.win32.image.wait_disappear(image_selectors, **options)`<br>`xbot.win32.image.wait_appear_from_window(hWnd, image_selectors, **options)`<br>`xbot.win32.image.wait_disappear_from_window(hWnd, image_selectors, **options)` | 7 / 1 | **SDK分支**。按原范围与出现/消失条件等待。 保持多图any/all、超时和返回值。<br>签名：[1](#api-400) [2](#api-402) [3](#api-401) [4](#api-403) |
| 120 | 鼠标悬停在图像上<br>`image.hover` | `xbot_visual.image.hover` | `xbot.win32.image.hover(image_selectors, **options)`<br>`xbot.win32.image.hover_on_window(hWnd, image_selectors, **options)` | 9 / 0 | **SDK分支**。按原范围悬浮图像。 保持相似度、偏移、移动与延迟。<br>签名：[1](#api-398) [2](#api-399) |
| 121 | 点击图像<br>`image.click` | `xbot_visual.image.click` | `xbot.win32.image.click(image_selectors, **options)`<br>`xbot.win32.image.dblclick(image_selectors, **options)`<br>`xbot.win32.image.click_on_window(hwnd, image_selectors, **options)`<br>`xbot.win32.image.dblclick_on_window(hwnd, image_selectors, **options)` | 13 / 0 | **SDK分支**。屏幕/窗口、单击/双击按原模式选择；双击接口不声明 button/keys，不可原样转发全部单击参数。<br>签名：[1](#api-394) [2](#api-396) [3](#api-395) [4](#api-397) |
| 122 | IF 图像存在<br>`image.exist` | `xbot_visual.image.exist` | `xbot.win32.image.wait_appear(image_selectors, wait_all=wait_all, timeout=0)`<br>`xbot.win32.image.wait_appear_from_window(hwnd, image_selectors, wait_all=wait_all, timeout=0)` | 5 / 0 | **SDK+Python**。用 timeout=0 做即时检查；原不存在模式对结果取反；窗口/屏幕、全部/任意图像按原设置，找图失败不代表识别引擎异常。<br>签名：[1](#api-400) [2](#api-401) |

<a id="group-15"></a>

### 15. JSON（2 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 123 | Json转换成文本<br>`json.to_text` | `xbot_visual.json.to_text` | `json.dumps(value, ensure_ascii=False, **options)` | 1 / 1 | **Python**。保持缩进、Unicode、日期自定义编码与键顺序。 |
| 124 | 转换成Json对象<br>`json.to_json` | `xbot_visual.json.to_json` | `json.loads(text)` | 1 / 1 | **Python**。原名称表示解析文本，不是序列化；保留数字、空值和错误。 |

<a id="group-16"></a>

### 16. 列表（15 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 125 | 新建列表<br>`list.create` | `xbot_visual.list.create` | `items = []` | 0 / 1 | **Python**。不把文本整体拆成字符或意外复制对象。 |
| 126 | 清空列表<br>`list.clear` | `xbot_visual.list.clear` | `items.clear()` | 1 / 0 | **Python**。原地清空，不以lst=[]替代共享引用。 |
| 127 | 列表插入一项<br>`list.append_or_insert` | `xbot_visual.list.append_or_insert` | `items.append(value)`<br>`items.insert(index, value)` | 4 / 0 | **Python**。保留索引、原地修改和返回值。 |
| 128 | 修改列表指定位置项的值<br>`list.set_elem` | `xbot_visual.list.set_elem` | `items[index] = value` | 3 / 0 | **Python**。保持负索引、越界和原地修改。 |
| 129 | 获取列表指定位置项<br>`list.get_elem` | `xbot_visual.list.get_elem` | `items[index]` | 2 / 1 | **Python**。保持负索引和越界异常。 |
| 130 | 获取列表指定项的位置<br>`list.get_index` | `xbot_visual.list.get_index` | `items.index(value)` | 2 / 1 | **Python**。若原返回-1需单独处理ValueError；保留起止范围。 |
| 131 | 删除列表一项<br>`list.remove` | `xbot_visual.list.remove` | `del items[index]`<br>`items.remove(value)` | 4 / 0 | **Python**。remove_way=index 时按位置原地删除；elem 时 remove 只删首个相等项，缺失行为按原流程核对。 |
| 132 | 列表排序<br>`list.sort` | `xbot_visual.list.sort` | `items.sort(**options)` | 2 / 0 | **Python**。混合类型、数字字符串、稳定排序和返回值须核对。 |
| 133 | 列表随机排序<br>`list.shuffle` | `xbot_visual.list.shuffle` | `random.shuffle(items)` | 1 / 0 | **Python**。原地修改，保持随机源约定。 |
| 134 | 合并列表<br>`list.extend` | `xbot_visual.list.extend` | `result = items1 + items2` | 2 / 1 | **Python**。目录声明返回合并后的新列表；示例不修改两个输入列表，实际别名语义仍需对照原流程。 |
| 135 | 反转列表<br>`list.reverse` | `xbot_visual.list.reverse` | `items.reverse()` | 1 / 0 | **Python**。前者返回None，后者创建新列表。 |
| 136 | 列表去重<br>`list.remove_duplicate` | `xbot_visual.list.remove_duplicate` | `result = list(dict.fromkeys(items))` | 1 / 0 | **Python**。示例仅适用可哈希元素且保持首次顺序；嵌套列表/字典需按相等性稳定去重。 |
| 137 | 获取两个列表的相同项<br>`list.get_duplicate` | `xbot_visual.list.get_duplicate` | `[value for value in items1 if value in items2]` | 2 / 1 | **Python**。示例是保留 items1 顺序和重复项的成员过滤；原重复次数/去重规则仍需对照，不能改用 set。 |
| 138 | 过滤列表中的多项<br>`list.remove_list` | `xbot_visual.list.remove_list` | `[value for value in items1 if value not in items2]` | 2 / 1 | **Python**。示例是保留 items1 顺序和重复项的成员过滤；原重复次数/去重规则仍需对照，不能改用 set。 |
| 139 | 获取列表长度<br>`list.get_len` | `xbot_visual.list.get_len` | `len(items)` | 1 / 1 | **Python**。保持原输入校验和整数输出。 |

<a id="group-17"></a>

### 17. 手机连接（3 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 140 | 连接手机<br>`mobile.connect_device` | `xbot_visual.mobile.connect_device` | `xbot.mobile.connect_by_custom_name(custom_name, **options)` | 8 / 3 | **SDK**。按原设备配置选择后端和连接入口。 不能把Appium参数强塞到u2；先核对原模式。<br>签名：[1](#api-241) |
| 141 | 连接手机<br>`mobile.connect` | `xbot_visual.mobile.connect` | `xbot.mobile.connect(appium_url, platform_name, platform_version, device_name, **options)`<br>`xbot.mobile.connect_by_custom_name(custom_name, **options)` | 8 / 1 | **SDK分支**。按原手动参数/设备别名模式连接。 保持设备身份、后端和additional_capabilities，不连接第一台设备代替。<br>签名：[1](#api-240) [2](#api-241) |
| 142 | 连接多台手机<br>`mobile.all_connect` | `xbot_visual.mobile.all_connect` | `xbot.mobile.appium.connect_multi(ingore_failed_device, devices)` | 5 / 2 | **SDK**。仅在原Appium多设备模式匹配时使用。 保持设备顺序、忽略失败设置和结果形状。<br>签名：[1](#api-228) |

<a id="group-18"></a>

### 18. 手机元素（11 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 143 | 点击元素(手机)<br>`mobile.element.click` | `xbot_visual.mobile.element.click` | `mobile_element.click(**options)`<br>`mobile_element.dblclick(**options)`<br>`mobile_element.longpress(**options)` | 5 / 0 | **SDK分支**。click/dbclick/longpress 分别对应；签名由当前 SDK 源码与 code.activities.xml 核对，运行索引未列出后两项。<br>签名：[1](#api-191) [2](#api-192) [3](#api-197) |
| 144 | 获取图像坐标(手机)<br>`mobile.element.find_images` | `xbot_visual.mobile.element.find_images` | `session.find_images(image_selectors, sudoku_part, offset_x, offset_y)` | 6 / 1 | **SDK**。按原Appium图像定位配置调用。 其他后端需单独核对；保持图像组、偏移和返回形状。<br>签名：[1](#api-232) |
| 145 | IF 图像存在(手机)<br>`mobile.element.exist_images` | `xbot_visual.mobile.element.exist_images` | `session.exist_images(image_selectors, exist_mode, is_find_all_images)` | 4 / 0 | **SDK**。按原图像存在模式调用。 保留任意/全部和取反规则。<br>签名：[1](#api-230) |
| 146 | 等待图像(手机)<br>`mobile.element.wait_images` | `xbot_visual.mobile.element.wait_images` | `session.wait_appear(image_selectors, **options)`<br>`session.wait_disappear(image_selectors, **options)` | 6 / 1 | **SDK分支**。按原后端和出现/消失条件等待图像。 保持wait_all、timeout与返回值。<br>签名：[1](#api-238) [2](#api-239) |
| 147 | 输入文本(手机)<br>`mobile.element.input` | `xbot_visual.mobile.element.input` | `mobile_element.input(text, **options)`<br>`session.sys_input(text, append, end_with_enter, **options)` | 7 / 0 | **SDK分支**。指定输入框使用元素 input；光标所在位置使用 Appium 会话 sys_input；不要对 focus 模式擅自定位另一个输入框。<br>签名：[1](#api-196) [2](#api-236) |
| 148 | 获取手机元素信息<br>`mobile.element.get_details` | `xbot_visual.mobile.element.get_details` | `mobile_element.get_text()`<br>`mobile_element.get_attribute(name)`<br>`mobile_element.get_bounding()` | 4 / 1 | **SDK分支**。按原详情枚举读取。 文本、属性与边界类型不同。<br>签名：[1](#api-195) [2](#api-193) [3](#api-194) |
| 149 | 元素截图(手机)<br>`mobile.element.screenshot` | `xbot_visual.mobile.element.screenshot` | `mobile_element.screenshot(folder_path, **options)` | 5 / 1 | **SDK**。先取得原设备中的元素；保持点击/双击/长按、超时、定位类型、截图路径与返回值。<br>签名：[1](#api-198) |
| 150 | 等待元素(手机)<br>`mobile.element.wait` | `xbot_visual.mobile.element.wait` | `session.find_with_timeout(selector, state=state, timeout=timeout)` | 5 / 1 | **SDK**。原 appear/disappear 可直接传 state；此方法是 Appium 后端接口，其他后端需核对；保留原无限等待设置。<br>签名：[1](#api-233) |
| 151 | 获取元素对象(手机)<br>`mobile.element.get_element` | `xbot_visual.mobile.element.get_element` | `session.find(selector_value, **options)`<br>`session.find_by_id(selector_value, **options)`<br>`session.find_by_accessibility_id(selector_value, **options)`<br>`session.find_by_label_name(selector_value, **options)`<br>`session.find_by_xpath(selector_value, **options)`<br>`session.find_by_uiautomator_selector(selector_value, **options)`<br>`session.find_by_text(text, **options)` | 4 / 1 | **SDK分支**。xbot_selector/id/accessibility_id/label_name/xpath/uiautomator_selector/text 分别对应方法；text 方法已核对 Appium 后端，其他后端需核对。<br>签名：[1](#api-204) [2](#api-212) [3](#api-211) [4](#api-213) [5](#api-215) [6](#api-214) [7](#api-231) |
| 152 | 获取相似元素列表(手机)<br>`mobile.element.get_all_elements` | `xbot_visual.mobile.element.get_all_elements` | `elements = session.find_all(selector, **options)`<br>`elements = session.find_all_by_xpath(xpath_selector, **options)` | 6 / 1 | **SDK+Python**。xbot_selector/id/accessibility_id/label_name/xpath/uiautomator_selector 分别用 find_all/find_all_by_id/find_all_by_accessibility_id/find_all_by_label_name/find_all_by_xpath/find_all_by_uiautomator_selector；text/attr 输出再逐元素读取。<br>签名：[1](#api-205) [2](#api-207) [3](#api-206) [4](#api-208) [5](#api-210) [6](#api-209) |
| 153 | 循环相似元素(手机)<br>`mobile.element.foreach_element` | `xbot_visual.mobile.element.iter_all_elements` | `for mobile_element in session.find_all(selector, **options): ...` | 9 / 2 | **SDK+Python**。按原定位方式构造选择器；operation=text/attr 时取对应值，保留原输出和迭代顺序。<br>签名：[1](#api-205) |

<a id="group-19"></a>

### 19. 手机会话（18 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 154 | 断开手机连接<br>`mobile.session.close` | `xbot_visual.mobile.session.close` | `session.close()` | 1 / 0 | **SDK**。在原设备会话上调用；保持Android/iOS、Appium/u2后端、方向、手势单位、剪贴板与应用身份。<br>签名：[1](#api-201) |
| 155 | 滑动手机屏幕<br>`mobile.session.swipe` | `xbot_visual.mobile.session.swipe` | `session.swipe(start_point_x, start_point_y, end_point_x, end_point_y, **options)` | 11 / 0 | **SDK**。在原设备会话上调用；保持Android/iOS、Appium/u2后端、方向、手势单位、剪贴板与应用身份。<br>签名：[1](#api-226) |
| 156 | 点击按键<br>`mobile.session.press_key` | `xbot_visual.mobile.session.press_key` | `session.back(**options)`<br>`session.home(**options)`<br>`session.enter(**options)`<br>`session.switchapp(**options)` | 3 / 0 | **SDK分支**。将原按键枚举映射到对应方法；其他键不自动降级。 home/back/enter/switch 分别调用；switch 对应 switchapp。保留延迟、设备后端与不支持键报错。<br>签名：[1](#api-199) [2](#api-220) [3](#api-203) [4](#api-227) |
| 157 | 获取手机屏幕方向<br>`mobile.session.getoriention` | `xbot_visual.mobile.session.getoriention` | `session.getoriention()` | 1 / 1 | **SDK**。在原设备会话上调用；保持Android/iOS、Appium/u2后端、方向、手势单位、剪贴板与应用身份。<br>签名：[1](#api-219) |
| 158 | 旋转手机屏幕<br>`mobile.session.setoriention` | `xbot_visual.mobile.session.setoriention` | `session.setoriention(screenOrientation)` | 2 / 0 | **SDK**。在原设备会话上调用；保持Android/iOS、Appium/u2后端、方向、手势单位、剪贴板与应用身份。<br>签名：[1](#api-225) |
| 159 | 屏幕截图(手机)<br>`mobile.session.screenshot` | `xbot_visual.mobile.session.screenshot` | `session.screenshot(folder_path, **options)` | 3 / 0 | **SDK**。在原设备会话上调用；保持Android/iOS、Appium/u2后端、方向、手势单位、剪贴板与应用身份。<br>签名：[1](#api-223) |
| 160 | IF 手机包含<br>`mobile.session.contains_element` | `xbot_visual.mobile.session.contains_element` | `session.contains_element(selector)` | 3 / 0 | **SDK**。在原设备会话上调用；保持Android/iOS、Appium/u2后端、方向、手势单位、剪贴板与应用身份。<br>签名：[1](#api-202) |
| 161 | 点击屏幕(手机)<br>`mobile.session.click` | `xbot_visual.mobile.session.click` | `session.click(point_x, point_y, **options)` | 11 / 0 | **SDK**。在原设备会话上调用；保持Android/iOS、Appium/u2后端、方向、手势单位、剪贴板与应用身份。<br>签名：[1](#api-200) |
| 162 | 获取手机UI树<br>`mobile.session.get_page_source` | `xbot_visual.mobile.session.get_page_source` | `session.get_page_source()` | 1 / 1 | **SDK**。在原设备会话上调用；保持Android/iOS、Appium/u2后端、方向、手势单位、剪贴板与应用身份。<br>签名：[1](#api-217) |
| 163 | 锁定屏幕(手机）<br>`mobile.session.lock_screen` | `xbot_visual.mobile.session.lock_screen` | `session.lock_screen()` | 1 / 0 | **SDK**。在原设备锁屏。 保持后端和设备权限。<br>签名：[1](#api-234) |
| 164 | 解锁屏幕(手机)<br>`mobile.session.unlock_screen` | `xbot_visual.mobile.session.unlock_screen` | `session.unlock_screen()` | 1 / 0 | **SDK**。在原设备解锁。 不添加原来没有的凭据或绕过方式。<br>签名：[1](#api-237) |
| 165 | 获取手机剪切板文本<br>`mobile.session.get_clipboard_text` | `xbot_visual.mobile.session.get_clipboard_text` | `session.get_clipboard_text()` | 1 / 1 | **SDK**。在原设备会话上调用；保持Android/iOS、Appium/u2后端、方向、手势单位、剪贴板与应用身份。<br>签名：[1](#api-216) |
| 166 | 发送文本到剪切板(手机)<br>`mobile.session.set_clipboard_text` | `xbot_visual.mobile.session.set_clipboard_text` | `session.set_clipboard_text(value)` | 2 / 0 | **SDK**。在原设备会话上调用；保持Android/iOS、Appium/u2后端、方向、手势单位、剪贴板与应用身份。<br>签名：[1](#api-224) |
| 167 | 获取手机连接详情<br>`mobile.session.get_session_detail` | `xbot_visual.mobile.session.get_session_detail` | `session.get_session_detail()` | 1 / 1 | **SDK**。在原设备会话上调用；保持Android/iOS、Appium/u2后端、方向、手势单位、剪贴板与应用身份。<br>签名：[1](#api-218) |
| 168 | 打开手机APP<br>`mobile.session.open_app` | `xbot_visual.mobile.session.open_app` | `session.open_app(package_name)` | 2 / 0 | **SDK**。按原设备后端打开指定包名。 包名、Activity、启动等待与已运行行为需核对。<br>签名：[1](#api-235) |
| 169 | 关闭手机APP<br>`mobile.session.close_app` | `xbot_visual.mobile.session.close_app` | `session.close_app(package_name)` | 2 / 0 | **SDK**。按原设备后端关闭指定包。 不等于关闭整个设备会话。<br>签名：[1](#api-229) |
| 170 | 发送文件到手机<br>`mobile.session.push_file` | `xbot_visual.mobile.session.push_file` | `session.push_file(file_path, path_on_device)` | 3 / 0 | **SDK**。在原设备会话上调用；保持Android/iOS、Appium/u2后端、方向、手势单位、剪贴板与应用身份。<br>签名：[1](#api-222) |
| 171 | 获取手机文件<br>`mobile.session.pull_file` | `xbot_visual.mobile.session.pull_file` | `session.pull_file(path_on_device, file_path)` | 3 / 0 | **SDK**。在原设备会话上调用；保持Android/iOS、Appium/u2后端、方向、手势单位、剪贴板与应用身份。<br>签名：[1](#api-221) |

<a id="group-20"></a>

### 20. 自然语言处理（4 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 172 | 文本分词<br>`nlp.lexical_analysis` | `xbot_visual.nlp.lexical_analysis` | `engine.lexical_analysis(text, flag)` | 3 / 1 | **SDK分支**。在原百度/腾讯/影刀实例上选择相应方法；认证、分词标记、输出对象字段和原始响应需保留。<br>签名：[1](#api-13) [2](#api-24) [3](#api-19) |
| 173 | 实体抽取<br>`nlp.lexical_analysis_include_location` | `xbot_visual.nlp.lexical_analysis_include_location` | `engine.lexical_analysis_include_location(text, flag)` | 4 / 1 | **SDK分支**。在原百度/腾讯/影刀实例上选择相应方法；认证、分词标记、输出对象字段和原始响应需保留。<br>签名：[1](#api-14) [2](#api-25) [3](#api-20) |
| 174 | 情感倾向分析<br>`nlp.sentiment_analysis` | `xbot_visual.nlp.sentiment_analysis` | `engine.sentiment_analysis(text)` | 2 / 1 | **SDK分支**。在原百度/腾讯/影刀实例上选择相应方法；认证、分词标记、输出对象字段和原始响应需保留。<br>签名：[1](#api-15) [2](#api-26) [3](#api-21) |
| 175 | 文本相似度分析<br>`nlp.text_similarity` | `xbot_visual.nlp.text_similarity` | `engine.text_similarity(src_text, target_text)` | 3 / 1 | **SDK分支**。在原提供方实例上调用；原提供方支持范围与返回对象字段需适配。ShadowBot.text_similarity 的形参叫 target_texts，按其签名保留原单值/列表规则。<br>签名：[1](#api-16) [2](#api-27) [3](#api-22) |

<a id="group-21"></a>

### 21. OCR（17 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 176 | 识别图像文本(OCR)<br>`ocr.OCRToText` | `xbot_visual.ocr.ocr_to_text` | `engine.ocr_from_file(image_path, **options)`<br>`engine.ocr_from_window(hwnd, **options)`<br>`engine.ocr_from_screen(**options)`<br>`engine.ocr_from_clipboard_image(**options)` | 12 / 1 | **SDK分支**。在原提供方实例按图片来源选择继承的OCR接口。 在原提供方 engine 实例上调用；需适配原属性对象/原始响应。网页图片须保留原取图方式；区域、edition、DPI和结果列表不能丢。<br>签名：[1](#api-33) [2](#api-35) [3](#api-34) [4](#api-32) |
| 177 | 配置AI引擎<br>`ocr.CreateAIEngine` | `xbot_visual.ocr.create_ai_engine` | `engine = xbot.ai.ShadowBot()`<br>`engine = xbot.ai.BaiduAI(api_key=api_key, secret_key=secret_key)`<br>`engine = xbot.ai.TencentAI(secret_id=secret_id, secret_key=secret_key, token=token)`<br>`engine = xbot.ai.AliyunAI(app_code=app_code)` | 4 / 1 | **SDK分支**。按 engine 选择一个构造器；使用平台账号时保留原认证方式，不把缺失凭证填成空字符串。xbot.ai.__init__ 已公开导出这些类。<br>签名：[1](#api-17) [2](#api-12) [3](#api-23) [4](#api-11) |
| 178 | 通用文字识别(含位置)<br>`ocr.general_text_with_location` | `xbot_visual.ocr.general_text_with_location` | `result = xbot.ocr.general_text_with_location(image_source=image_source, **options)`<br>`result = engine.general(image, **provider_options)` | 31 / 1 | **SDK分支**。便捷接口适合默认识别；原指定提供方、精度、正反面、风险/PDF 等高级选项时使用对应 engine 方法（非固定第一个提供方）。返回 normalized list 与原属性对象不同，需适配原字段/原始响应；区域裁剪仅对屏幕/窗口类来源生效。<br>签名：[1](#api-244) [2](#api-46) [3](#api-36) |
| 179 | 通用文字识别<br>`ocr.general_text` | `xbot_visual.ocr.general_text` | `result = xbot.ocr.general_text(image_source=image_source, **options)`<br>`result = engine.general_basic(image, **provider_options)` | 29 / 1 | **SDK分支**。便捷接口适合默认识别；原指定提供方、精度、正反面、风险/PDF 等高级选项时使用对应 engine 方法（非固定第一个提供方）。返回 normalized list 与原属性对象不同，需适配原字段/原始响应；区域裁剪仅对屏幕/窗口类来源生效。<br>签名：[1](#api-243) [2](#api-47) [3](#api-38) [4](#api-65) [5](#api-56) |
| 180 | IF 屏幕上存在文本(OCR)<br>`ocr.if_text_on_screen` | `xbot_visual.ocr.if_text_on_screen` | `any(target_text in line for line in engine.ocr_from_screen(**options))`<br>`any(re.search(pattern, line) for line in engine.ocr_from_window(hwnd, **options))` | 14 / 0 | **SDK+Python**。普通文本/正则、屏幕/窗口示例；按原来源和匹配规则组合，desired_state=not_exist 时取反；识别引擎异常必须传播。<br>签名：[1](#api-34) [2](#api-35) |
| 181 | 等待文本(OCR)<br>`ocr.wait_text_on_screen` | `xbot_visual.ocr.wait_text_on_screen` | `wait_until(text_condition, timeout=timeout_seconds, interval=interval)` | 16 / 1 | **SDK+Python**。text_condition 是执行上项 OCR 后按原文本/正则和出现/消失条件返回 bool 的回调；wait_until 见下方组合写法；不设超时传 None，异常不吞掉。<br>签名：[1](#api-34) [2](#api-35) [3](#api-258) |
| 182 | 鼠标悬停在文本上(OCR)<br>`ocr.hover_on_text` | `xbot_visual.ocr.hover_on_text` | `engine.hover_on_text_in_screen(target_text, **options)`<br>`engine.hover_on_text_in_window(hwnd, target_text, **options)` | 13 / 0 | **SDK分支**。按原范围在原引擎实例调用。 在原提供方 engine 实例上调用；需适配原属性对象/原始响应。保持目标文本、occurrence、anchor、edition和delay_after。<br>签名：[1](#api-30) [2](#api-31) |
| 183 | 点击文本(OCR)<br>`ocr.click_text` | `xbot_visual.ocr.click_text` | `engine.click_text_in_screen(target_text, **options)`<br>`engine.click_text_in_window(hwnd, target_text, **options)` | 17 / 0 | **SDK分支**。按原范围和引擎点击识别文本。 在原提供方 engine 实例上调用；需适配原属性对象/原始响应。保持出现次数、锚点、按钮/双击、超时和动作延迟。<br>签名：[1](#api-28) [2](#api-29) |
| 184 | 增值税发票识别<br>`ocr.vat_invoice` | `xbot_visual.ocr.vat_invoice` | `result = xbot.ocr.vat_invoice(image_source=image_source, **options)`<br>`result = engine.vat_invoice(image, **provider_options)` | 6 / 1 | **SDK分支**。便捷接口适合默认识别；原指定提供方、精度、正反面、风险/PDF 等高级选项时使用对应 engine 方法（非固定第一个提供方）。返回 normalized list 与原属性对象不同，需适配原字段/原始响应；区域裁剪仅对屏幕/窗口类来源生效。<br>签名：[1](#api-250) [2](#api-53) [3](#api-44) [4](#api-71) [5](#api-63) |
| 185 | 身份证识别<br>`ocr.id_card` | `xbot_visual.ocr.id_card` | `result = xbot.ocr.id_card(image_source=image_source, **options)`<br>`result = engine.id_card(image, **provider_options)` | 18 / 1 | **SDK分支**。便捷接口适合默认识别；原指定提供方、精度、正反面、风险/PDF 等高级选项时使用对应 engine 方法（非固定第一个提供方）。返回 normalized list 与原属性对象不同，需适配原字段/原始响应；区域裁剪仅对屏幕/窗口类来源生效。<br>签名：[1](#api-245) [2](#api-48) [3](#api-39) [4](#api-66) [5](#api-57) |
| 186 | 车牌识别<br>`ocr.license_plate` | `xbot_visual.ocr.license_plate` | `result = xbot.ocr.license_plate(image_source=image_source, **options)`<br>`result = engine.license_plate(image, **provider_options)` | 6 / 1 | **SDK分支**。便捷接口适合默认识别；原指定提供方、精度、正反面、风险/PDF 等高级选项时使用对应 engine 方法（非固定第一个提供方）。返回 normalized list 与原属性对象不同，需适配原字段/原始响应；区域裁剪仅对屏幕/窗口类来源生效。<br>签名：[1](#api-246) [2](#api-49) [3](#api-40) [4](#api-67) [5](#api-58) |
| 187 | 银行卡识别<br>`ocr.bank_card` | `xbot_visual.ocr.bank_card` | `result = xbot.ocr.bank_card(image_source=image_source, **options)`<br>`result = engine.bank_card(image, **provider_options)` | 5 / 1 | **SDK分支**。便捷接口适合默认识别；原指定提供方、精度、正反面、风险/PDF 等高级选项时使用对应 engine 方法（非固定第一个提供方）。返回 normalized list 与原属性对象不同，需适配原字段/原始响应；区域裁剪仅对屏幕/窗口类来源生效。<br>签名：[1](#api-242) [2](#api-45) [3](#api-37) [4](#api-64) [5](#api-54) |
| 188 | 卡证识别<br>`ocr.id_license_discern` | `xbot_visual.ocr.id_license_discern` | `xbot.ocr.id_card(image_source=image_source, **options)`<br>`xbot.ocr.bank_card(image_source=image_source, **options)`<br>`xbot.ocr.license_plate(image_source=image_source, **options)` | 22 / 1 | **SDK分支**。id_type：id_card/blank_card/license_plate，其中 blank_card 是原目录拼写，映射 bank_card；按类型只调用一个方法；高级参数用对应提供方 engine 方法，保留原返回结构。<br>签名：[1](#api-245) [2](#api-242) [3](#api-246) [4](#api-57) [5](#api-54) [6](#api-58) |
| 189 | 火车票识别<br>`ocr.train_ticket` | `xbot_visual.ocr.train_ticket` | `result = xbot.ocr.train_ticket(image_source=image_source, **options)`<br>`result = engine.train_ticket(image, **provider_options)` | 4 / 1 | **SDK分支**。便捷接口适合默认识别；原指定提供方、精度、正反面、风险/PDF 等高级选项时使用对应 engine 方法（非固定第一个提供方）。返回 normalized list 与原属性对象不同，需适配原字段/原始响应；区域裁剪仅对屏幕/窗口类来源生效。<br>签名：[1](#api-249) [2](#api-52) [3](#api-43) [4](#api-70) [5](#api-61) |
| 190 | 出租车票识别<br>`ocr.taxi_invoice` | `xbot_visual.ocr.taxi_invoice` | `result = xbot.ocr.taxi_invoice(image_source=image_source, **options)`<br>`result = engine.taxi_invoice(image, **provider_options)` | 4 / 1 | **SDK分支**。便捷接口适合默认识别；原指定提供方、精度、正反面、风险/PDF 等高级选项时使用对应 engine 方法（非固定第一个提供方）。返回 normalized list 与原属性对象不同，需适配原字段/原始响应；区域裁剪仅对屏幕/窗口类来源生效。<br>签名：[1](#api-248) [2](#api-51) [3](#api-42) [4](#api-69) [5](#api-60) |
| 191 | 票据识别<br>`ocr.note_discern` | `xbot_visual.ocr.note_discern` | `xbot.ocr.vat_invoice(image_source=image_source, **options)`<br>`xbot.ocr.taxi_invoice(image_source=image_source, **options)`<br>`xbot.ocr.train_ticket(image_source=image_source, **options)` | 7 / 1 | **SDK分支**。note_type：vat_invoice/taxi_invoice/train_ticket；按类型只调用一个方法；高级参数用对应提供方 engine 方法，保留原返回结构。<br>签名：[1](#api-250) [2](#api-248) [3](#api-249) [4](#api-63) [5](#api-60) [6](#api-61) |
| 192 | 表格识别<br>`ocr.table` | `xbot_visual.ocr.table` | `result = xbot.ocr.table(image_source=image_source, **options)`<br>`result = engine.table(image, **provider_options)` | 10 / 1 | **SDK分支**。便捷接口适合默认识别；原指定提供方、精度、正反面、风险/PDF 等高级选项时使用对应 engine 方法（非固定第一个提供方）。返回 normalized list 与原属性对象不同，需适配原字段/原始响应；区域裁剪仅对屏幕/窗口类来源生效。<br>签名：[1](#api-247) [2](#api-50) [3](#api-41) [4](#api-68) [5](#api-59) |

<a id="group-22"></a>

### 22. PDF（5 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 193 | PDF提取文本<br>`pdf.extract_text` | `xbot_visual.pdf.extract_text` | `xbot.pdf.extract_text(path, from_page, to_page, **options)` | 7 / 1 | **SDK**。保持页码边界、密码、输出命名与返回文件列表；不要改变页码基准。<br>签名：[1](#api-253) |
| 194 | PDF提取图片<br>`pdf.extract_images` | `xbot_visual.pdf.extract_images` | `xbot.pdf.extract_images(path, from_page, to_page, save_to_dir, **options)` | 9 / 1 | **SDK**。保持页码边界、密码、输出命名与返回文件列表；不要改变页码基准。<br>签名：[1](#api-251) |
| 195 | 导出新PDF文档<br>`pdf.extract_pages` | `xbot_visual.pdf.extract_pages` | `xbot.pdf.extract_pages(path, from_page, to_page, save_to, **options)` | 9 / 1 | **SDK**。保持页码边界、密码、输出命名与返回文件列表；不要改变页码基准。<br>签名：[1](#api-252) |
| 196 | 合并PDF文档<br>`pdf.merge_pdfs` | `xbot_visual.pdf.merge_pdfs` | `xbot.pdf.merge_pdfs(paths, save_to, **options)` | 6 / 1 | **SDK**。保持页码边界、密码、输出命名与返回文件列表；不要改变页码基准。<br>签名：[1](#api-254) |
| 197 | 将PDF指定页另存为图片<br>`pdf.save_pages_to_images` | `xbot_visual.pdf.save_pages_to_images` | `xbot.pdf.save_pages_to_images(path, from_page, to_page, save_to_dir, **options)` | 9 / 1 | **SDK**。保持页码边界、密码、输出命名与返回文件列表；不要改变页码基准。<br>签名：[1](#api-255) |

<a id="group-23"></a>

### 23. 流程与模块（7 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 198 | 调用流程<br>`process.run` | —（未定义） | `subflow.run_business(**inputs)` | 4 / 1 | **Python组合**。示意已迁移子流程的普通函数调用，subflow/run_business 由实际模块定义；未迁移 VisualFlow 没有通用 xbot 一行替代，需保留正式流程调用。 |
| 199 | 调用模块<br>`process.invoke_module` | —（未定义） | `result = xbot.utility.invoke_module(module, package_name, function_name, params)` | 4 / 1 | **SDK**。普通静态模块优先 import 后直接调用业务函数；动态调用保留包名、params 和输出，不混用 main(args) 与业务签名。<br>签名：[1](#api-260) |
| 200 | 退出当前流程<br>`process.return` | —（未定义） | `return` | 0 / 0 | **Python**。在当前流程对应函数内返回；先按模块契约写回所有 Out 参数。 |
| 201 | 终止应用<br>`process.exit` | —（未定义） | `raise SystemExit()` | 0 / 0 | **Python组合**。Python 应用整体退出方案；应用入口和各层调用必须传递此信号，不能把普通 return 当整个应用停止；平台运行器是否拦截仍需验收。 |
| 202 | 获取应用参数<br>`process.get_app_params` | `xbot_visual.process.get_app_params` | `xbot.app.get_app_params(param_key)` | 1 / 1 | **SDK**。取得原应用参数，不使用当前模块args代替应用级存储。 保持作用域、默认值和对象类型。<br>签名：[1](#api-73) |
| 203 | 保存自定义数据<br>`process.write_to_storage` | `xbot_visual.process.write_to_storage` | `xbot.app.storage.write(key, content)` | 2 / 0 | **SDK**。使用原键和内容写入。 保持平台存储作用域，不改成本地临时字典。<br>签名：[1](#api-80) |
| 204 | 读取自定义数据<br>`process.read_from_storage` | `xbot_visual.process.read_from_storage` | `xbot.app.storage.read(key)` | 1 / 1 | **SDK**。使用原键读取。 保持缺失键、返回类型和存储作用域。<br>签名：[1](#api-79) |

<a id="group-24"></a>

### 24. 编程与异常（17 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 205 | 打印日志<br>`programing.log` | `xbot_visual.programing.log` | `xbot.app.logging.info(text, **options)`<br>`xbot.app.logging.warning(text, **options)`<br>`xbot.app.logging.error(text, **options)`<br>`xbot.app.logging.debug(text, **options)` | 2 / 0 | **SDK分支**。按原日志级别调用；用户可见调试输出用from xbot import print。 用户可见输出也可用 xbot.print(text)；按 info/warning/error/debug 原级别选择。级别枚举须显式映射，脱敏不是删除业务所需日志。<br>签名：[1](#api-77) [2](#api-78) [3](#api-75) [4](#api-74) |
| 206 | 未找到指令<br>`programing.undefined` | `xbot_visual.programing.undefined` | `raise RuntimeError("未找到原指令，需先修复依赖")` | 2 / 0 | **待补接口**。这是失效/未找到指令占位；先修复依赖并确定实际能力，不能静默 pass。 |
| 207 | 导出日志<br>`programing.exportlog` | `xbot_visual.programing.exportlog` | `xbot.app.logging.export(save_path)` | 2 / 1 | **SDK**。按SDK签名导出原范围日志。 保持路径、格式、覆盖和日志范围。<br>签名：[1](#api-76) |
| 208 | 等待<br>`programing.sleep` | `xbot_visual.programing.sleep` | `xbot.sleep(secs)` | 4 / 0 | **SDK**。from xbot import sleep；固定等待直接sleep(seconds)，随机等待先计算原分布时长。 固定等待使用 xbot.sleep(seconds)；随机等待先按原分布计算秒数。<br>签名：[1](#api-258) |
| 209 | 设置变量<br>`programing.variable` | `xbot_visual.programing.variable` | `value = expression` | 2 / 1 | **Python**。不能把False、0、None或空列表转为字符串。 |
| 210 | 产生随机数<br>`programing.random_int` | `xbot_visual.programing.random_int` | `random.randint(start_number, stop_number)` | 2 / 1 | **Python**。两端均包含；保持整数转换与非法范围行为。 |
| 211 | 插入代码段(Python)<br>`programing.snippet` | —（未定义） | `直接嵌入原 Python 代码段` | 1 / 0 | **Python**。保留 globals/locals、输入输出和异常作用域，不需要再调用 xbot_visual。 |
| 212 | 添加备注说明<br>`programing.comment` | —（未定义） | `# 备注内容` | 1 / 0 | **Python**。Python 注释。 |
| 213 | 折叠开始<br>`programing.region` | —（未定义） | `# region 区域名称` | 1 / 0 | **Python**。编辑器折叠标记，无独立运行时调用。 |
| 214 | 折叠结束<br>`programing.endregion` | —（未定义） | `# endregion` | 0 / 0 | **Python**。结束折叠标记。 |
| 215 | Try<br>`programing.try` | —（未定义） | `try: ...` | 0 / 0 | **Python**。开始原异常保护范围；仅保留有业务意义的异常处理。 |
| 216 | Catch<br>`programing.catch` | —（未定义） | `except ExpectedError as error: ...` | 0 / 1 | **Python**。ExpectedError 需替换为原捕获类型；不要无条件吞掉异常。 |
| 217 | Finally<br>`programing.finally` | —（未定义） | `finally: ...` | 0 / 0 | **Python**。保留原清理操作和执行顺序。 |
| 218 | End Try<br>`programing.endtry` | —（未定义） | `通过缩进结束 try/except/finally` | 0 / 0 | **Python**。没有对应函数调用。 |
| 219 | Raise<br>`programing.raise` | —（未定义） | `raise RuntimeError(reason)` | 1 / 0 | **Python**。示例为带原因的新异常；实际异常类型按原运行时契约确定。 |
| 220 | 开始批量等待<br>`programing.onDelayRunSwitch` | `xbot_visual.programing.on_delay_run_switch` | —；未确认公开等价接口 | 4 / 0 | **待补接口**。未确认公开的批量等待开关。可在指定作用域内为每个相关动作安排 xbot.sleep(delay)，但这属于组合改造；整个区块前/后只 sleep 一次不等价。 |
| 221 | 结束批量等待<br>`programing.offDelayRunSwitch` | `xbot_visual.programing.off_delay_run_switch` | —；未确认公开等价接口 | 0 / 0 | **待补接口**。未确认公开的批量等待开关。可在指定作用域内为每个相关动作安排 xbot.sleep(delay)，但这属于组合改造；整个区块前/后只 sleep 一次不等价。 |

<a id="group-25"></a>

### 25. 运行时数据表格（14 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 222 | 循环数据表格<br>`programing.databook.foreach` | `xbot_visual.programing.databook.foreach` | `for row_num in range(first_row, last_row + (1 if step > 0 else -1), step): ...`<br>`row = xbot.databook.get_row(row_num)` | 3 / 1 | **SDK+Python**。示意按行循环；原按列/区域循环改取 get_column/get_range，保留起止、正负步长、表头及输出行号/列名。<br>签名：[1](#api-96) [2](#api-97) [3](#api-92) [4](#api-95) |
| 223 | 激活Sheet页<br>`programing.databook.active` | `xbot_visual.programing.databook.active` | —；未确认公开等价接口 | 2 / 0 | **待补接口**。当前公开 xbot.databook/app.databook 中未核对到激活/创建运行时 Sheet 的等价能力；Excel 的 Sheet API 操作的是不同对象。 |
| 224 | 添加Sheet页<br>`programing.databook.create_sheet` | `xbot_visual.programing.databook.create_sheet` | —；未确认公开等价接口 | 2 / 0 | **待补接口**。当前公开 xbot.databook/app.databook 中未核对到激活/创建运行时 Sheet 的等价能力；Excel 的 Sheet API 操作的是不同对象。 |
| 225 | 删除数据表格行<br>`programing.databook.remove_row` | `xbot_visual.programing.databook.remove_row` | `xbot.databook.remove_rows(indices)` | 1 / 0 | **SDK**。操作当前运行时数据表；新接口行/数值列索引为正整数且从 1 开始，原负索引和 -1 哨兵先换算；按原读取/写入范围选择。<br>签名：[1](#api-102) |
| 226 | 删除数据表格列<br>`programing.databook.remove_column` | `xbot_visual.programing.databook.remove_column` | `xbot.databook.remove_columns(columns)` | 1 / 0 | **SDK**。操作当前运行时数据表；新接口行/数值列索引为正整数且从 1 开始，原负索引和 -1 哨兵先换算；按原读取/写入范围选择。<br>签名：[1](#api-101) |
| 227 | 清空数据表格<br>`programing.databook.remove_all_rows` | `xbot_visual.programing.databook.remove_all_rows` | `xbot.databook.clear()` | 0 / 0 | **SDK**。操作当前运行时数据表；新接口行/数值列索引为正整数且从 1 开始，原负索引和 -1 哨兵先换算；按原读取/写入范围选择。<br>签名：[1](#api-89) |
| 228 | 读取数据表格总行数<br>`programing.databook.get_row_count` | `xbot_visual.programing.databook.get_row_count` | `xbot.databook.get_row_count()` | 0 / 1 | **SDK**。操作当前运行时数据表；新接口行/数值列索引为正整数且从 1 开始，原负索引和 -1 哨兵先换算；按原读取/写入范围选择。<br>签名：[1](#api-97) |
| 229 | 写入内容至数据表格<br>`programing.databook.write_data_to_workbook` | `xbot_visual.programing.databook.write_data_to_workbook` | `xbot.databook.set_cell(**options)`<br>`xbot.databook.set_row(**options)`<br>`xbot.databook.set_column(**options)`<br>`xbot.databook.set_range(**options)`<br>`xbot.databook.append_row(**options)`<br>`xbot.databook.insert_row(**options)`<br>`xbot.databook.append_column(**options)`<br>`xbot.databook.insert_column(**options)` | 8 / 0 | **SDK分支**。操作当前运行时数据表；新接口行/数值列索引为正整数且从 1 开始，原负索引和 -1 哨兵先换算；按原读取/写入范围选择。<br>签名：[1](#api-103) [2](#api-107) [3](#api-104) [4](#api-106) [5](#api-88) [6](#api-100) [7](#api-87) [8](#api-99) |
| 230 | 读取数据表格内容<br>`programing.databook.read_data_from_workbook` | `xbot_visual.programing.databook.read_data_from_workbook` | `xbot.databook.get_cell(**options)`<br>`xbot.databook.get_row(**options)`<br>`xbot.databook.get_column(**options)`<br>`xbot.databook.get_range(**options)` | 11 / 1 | **SDK分支**。操作当前运行时数据表；新接口行/数值列索引为正整数且从 1 开始，原负索引和 -1 哨兵先换算；按原读取/写入范围选择。<br>签名：[1](#api-91) [2](#api-96) [3](#api-92) [4](#api-95) |
| 231 | 循环数据表格内容<br>`programing.databook.loop_data_from_workbook` | `xbot_visual.programing.databook.loop_data_from_workbook_with_return_item_location` | `for row_num in range(first_row, last_row + (1 if step > 0 else -1), step): ...`<br>`row = xbot.databook.get_row(row_num)` | 11 / 3 | **SDK+Python**。示意按行循环；原按列/区域循环改取 get_column/get_range，保留起止、正负步长、表头及输出行号/列名。<br>签名：[1](#api-96) [2](#api-97) [3](#api-92) [4](#api-95) |
| 232 | 数据表格导出<br>`programing.databook.export_data` | `xbot_visual.programing.databook.export_data` | `xbot.databook.export_data(file_path, **options)` | 4 / 1 | **SDK**。操作当前运行时数据表；新接口行/数值列索引为正整数且从 1 开始，原负索引和 -1 哨兵先换算；按原读取/写入范围选择。<br>签名：[1](#api-90) |
| 233 | 数据表格导入<br>`programing.databook.import_data` | `xbot_visual.programing.databook.import_data` | `xbot.databook.import_data(file_path, sheet_name, **options)` | 3 / 0 | **SDK**。操作当前运行时数据表；新接口行/数值列索引为正整数且从 1 开始，原负索引和 -1 哨兵先换算；按原读取/写入范围选择。<br>签名：[1](#api-98) |
| 234 | 获取列信息<br>`programing.databook.get_column_info` | `xbot_visual.programing.databook.get_column_info` | `xbot.databook.get_column_description(column)`<br>`xbot.databook.get_column_name_by_description(description)` | 3 / 1 | **SDK分支**。操作当前运行时数据表；新接口行/数值列索引为正整数且从 1 开始，原负索引和 -1 哨兵先换算；按原读取/写入范围选择。<br>签名：[1](#api-93) [2](#api-94) |
| 235 | 设置列信息<br>`programing.databook.set_column_info` | `xbot_visual.programing.databook.set_column_info` | `xbot.databook.set_column_description(column, description)` | 2 / 0 | **SDK**。操作当前运行时数据表；新接口行/数值列索引为正整数且从 1 开始，原负索引和 -1 哨兵先换算；按原读取/写入范围选择。<br>签名：[1](#api-105) |

<a id="group-26"></a>

### 26. 锁屏与解锁（3 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 236 | 屏幕锁屏<br>`win32.lock_screen` | `xbot_visual.win32.lock_screen` | `xbot.win32.lock_screen()` | 0 / 0 | **SDK**。保持目标窗口、物理/模拟输入、DPI坐标、按键、鼠标按钮、偏移和动作延迟。<br>签名：[1](#api-404) |
| 237 | 屏幕锁屏<br>`win32.rdp_lock_screen` | `xbot_visual.win32.rdp_lock_screen` | `xbot.win32.rdp_lock_screen(user_name, password)` | 2 / 0 | **SDK**。当前版本已有公开签名，保留远程桌面用户及密码参数。<br>签名：[1](#api-413) |
| 238 | 屏幕解锁<br>`win32.unlock_screen` | `xbot_visual.win32.unlock_screen` | `xbot.win32.unlock_screen(user_name, password)` | 2 / 0 | **SDK**。保持目标窗口、物理/模拟输入、DPI坐标、按键、鼠标按钮、偏移和动作延迟。<br>签名：[1](#api-423) |

<a id="group-27"></a>

### 27. 应用资源文件（4 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 239 | 读取资源文件内容<br>`resourcesfile.read` | `xbot_visual.resourcesfile.read` | `package.resources.get_text(filename, encoding=encoding)`<br>`package.resources.get_bytes(filename)` | 3 / 1 | **应用资源**。模块内先 from . import package；传应用资源名，保持随包资源解析和部署后路径。<br>签名：[1](#api-5) [2](#api-3) |
| 240 | 拷贝资源文件<br>`resourcesfile.copy_to` | `xbot_visual.resourcesfile.copy_to` | `package.resources.copy_to(filename, dest_filename)` | 3 / 0 | **应用资源**。模块内先 from . import package；传应用资源名，保持随包资源解析和部署后路径。<br>签名：[1](#api-1) |
| 241 | 获取资源文件路径<br>`resourcesfile.get_resourcesfile_path` | `xbot_visual.resourcesfile.get_resourcesfile_path` | `package.resources.get_path(filename)` | 1 / 1 | **应用资源**。模块内先 from . import package；传应用资源名，保持随包资源解析和部署后路径。<br>签名：[1](#api-4) |
| 242 | 将资源文件添加到剪切板<br>`resourcesfile.copy_to_clipboard` | `xbot_visual.resourcesfile.copy_to_clipboard` | `package.resources.copy_to_clipboard(filenames)` | 1 / 0 | **应用资源**。模块内先 from . import package；传应用资源名，保持随包资源解析和部署后路径。<br>签名：[1](#api-2) |

<a id="group-28"></a>

### 28. SAP（11 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 243 | 选中树节点(SAP)<br>`win32.element.expand_tree_and_select_node` | `xbot_visual.win32.element.expand_tree_and_select_node` | `sap_element.expand_tree_and_select_node(text_path)` | 4 / 1 | **SDK**。对原SAP树控件执行原路径。 普通UIA控件不可冒充SAPElement。<br>签名：[1](#api-375) |
| 244 | 点击工具栏按钮(SAP)<br>`win32.element.click_toolbar_button` | `xbot_visual.win32.element.click_toolbar_button` | `sap_element.click_toolbar_button(path, **options)` | 4 / 0 | **SDK**。按原标识点击SAP工具栏。 保留按钮标识、等待和返回异常。<br>签名：[1](#api-374) |
| 245 | 读取表格总行数(SAP)<br>`win32.element.get_table_row_count` | `xbot_visual.win32.element.get_table_row_count` | `sap_element.get_table_row_count()` | 3 / 1 | **SDK**。读取SAP表行数。 可见行与全部行区别不变。<br>签名：[1](#api-381) |
| 246 | 读取表格总列数(SAP)<br>`win32.element.get_table_column_count` | `xbot_visual.win32.element.get_table_column_count` | `sap_element.get_table_column_count()` | 3 / 1 | **SDK**。读取SAP表列数。 隐藏列规则不变。<br>签名：[1](#api-379) |
| 247 | 等待加载完成(SAP)<br>`win32.element.wait_load_completed` | `xbot_visual.win32.element.wait_load_completed` | `window.wait_load_completed(**options)` | 1 / 1 | **SDK**。在原SAP窗口等待。 不可替换为网页加载等待。<br>签名：[1](#api-373) |
| 248 | 启动事务(SAP)<br>`win32.element.call_transaction` | `xbot_visual.win32.element.call_transaction` | `window.call_transaction(tcode)` | 1 / 0 | **SDK**。在原SAP窗口执行事务。 事务参数、会话和同步等待不变。<br>签名：[1](#api-357) |
| 249 | 选中日期(SAP)<br>`win32.element.select_date_in_calendar` | `xbot_visual.win32.element.select_date_in_calendar` | `sap_element.select_date_by_date_range(start_date, end_date)`<br>`sap_element.select_date_by_week(year, week)` | 9 / 0 | **SDK分支**。按原日期/区间/周模式选择。 保持日期格式、起止包含和周编号，不换网页日期指令。<br>签名：[1](#api-383) [2](#api-384) |
| 250 | 获取状态栏信息(SAP)<br>`win32.element.read_status_bar` | `xbot_visual.win32.element.read_status_bar` | `window.read_status_bar()` | 0 / 2 | **SDK**。读取原SAP状态栏。 保持文本、状态类型与失败检查。<br>签名：[1](#api-364) |
| 251 | 选中菜单项(SAP)<br>`win32.element.select_menu_item` | `xbot_visual.win32.element.select_menu_item` | `window.select_menu_item(path, **options)` | 1 / 0 | **SDK**。按原SAP菜单路径选择。 保持逐层路径、模拟方式和延迟。<br>签名：[1](#api-366) |
| 252 | 读取表格内容(SAP)<br>`win32.element.get_table_cells` | `xbot_visual.win32.element.get_table_cells` | `sap_element.get_table_cell_text_by_rownum_and_columnnum(row_num, column_num)`<br>`sap_element.get_table_row_text_by_rownum(row_num)`<br>`sap_element.get_table_column_text_by_columnnum(column_num)`<br>`sap_element.get_table_area_text_by_area(start_row_num, end_row_num, start_column_num, end_column_num, **options)` | 13 / 1 | **SDK分支**。按原单元格/行/列/区域选择接口。 保持1起点、负索引、表头和一维/二维返回值。<br>签名：[1](#api-378) [2](#api-382) [3](#api-380) [4](#api-376) |
| 253 | 获取单元格(sap)<br>`win32.element.get_table_cell_by_rownum_and_columnnum` | `xbot_visual.win32.element.get_table_cell_by_rownum_and_columnnum` | `sap_element.get_table_cell_by_rownum_and_columnnum(row_num, column_num)` | 5 / 1 | **SDK**。按原行列定位SAP单元格。 保持行列基准和虚拟滚动行为。<br>签名：[1](#api-377) |

<a id="group-29"></a>

### 29. 操作系统与输入法（11 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 254 | 启动程序<br>`system.run_application` | `xbot_visual.system.run_application` | `xbot.utility.launch_process(exe_path, command_line_arguments, working_directory, wait_kind, timeout_for_wait_mainwindow, timeout_for_waitexit, window_style, start_as_admin)` | 6 / 2 | **SDK**。按原程序、参数、工作目录和等待方式启动。 保持窗口状态、管理员权限和等待超时；不额外提升权限。<br>签名：[1](#api-261) |
| 255 | 运行DOS命令<br>`system.run_dos_command` | `xbot_visual.system.run_dos_command` | `subprocess.run(command, shell=True, cwd=folder, capture_output=True, text=True, encoding=encoding)` | 3 / 3 | **Python**。输出、退出码、错误码和窗口可见性不变；不要拼接不可信参数。 |
| 256 | 终止程序<br>`system.terminal_process` | `xbot_visual.system.terminal_process` | `psutil.Process(pid).terminate()` | 3 / 0 | **Python组合**。未核对到通用 xbot 终止方法；示例需 psutil。按名称模式先 process_iter 精确筛出全部同名进程；terminate/kill、等待和权限按原规则实现。 |
| 257 | 截屏<br>`system.take_screenshot` | `xbot_visual.system.take_screenshot` | `xbot.win32.screenshot.save_screen_to_file(image_path, image_format, **options)`<br>`xbot.win32.screenshot.save_window_to_file(hwnd, image_path, image_format, **options)`<br>`xbot.win32.screenshot.save_screen_to_clipboard(**options)` | 9 / 1 | **SDK分支**。按原屏幕/窗口/区域与保存方式截图。 保留DPI、文件名、格式、窗口范围和剪贴板输出。<br>签名：[1](#api-419) [2](#api-420) [3](#api-418) |
| 258 | 设置输入法<br>`win32.set_ime` | `xbot_visual.win32.set_ime` | `xbot.win32.set_ime(lang)` | 1 / 0 | **SDK**。保持目标窗口、物理/模拟输入、DPI坐标、按键、鼠标按钮、偏移和动作延迟。<br>签名：[1](#api-422) |
| 259 | 获取输入法<br>`win32.get_ime` | `xbot_visual.win32.get_ime` | `xbot.win32.get_ime()` | 0 / 1 | **SDK**。保持目标窗口、物理/模拟输入、DPI坐标、按键、鼠标按钮、偏移和动作延迟。<br>签名：[1](#api-390) |
| 260 | 唤起屏幕保护<br>`system.open_screen_saver` | `xbot_visual.system.open_screen_saver` | `xbot.win32.screensaver.open_screen_saver(**options)` | 2 / 0 | **SDK**。打开原屏保。 保持显示文本和生命周期。<br>签名：[1](#api-417) |
| 261 | 设置屏保提示<br>`system.append_screen_saver_text` | `xbot_visual.system.append_screen_saver_text` | `xbot.win32.screensaver.append_screen_saver_text(text, **options)` | 2 / 0 | **SDK**。按原内容追加。 保持文本转换。<br>签名：[1](#api-414) |
| 262 | 清空屏保提示<br>`system.clear_screen_saver_text` | `xbot_visual.system.clear_screen_saver_text` | `xbot.win32.screensaver.clear()` | 0 / 0 | **SDK**。清空屏保内容。 不同于关闭屏保。<br>签名：[1](#api-415) |
| 263 | 关闭屏幕保护<br>`system.close_screen_saver` | `xbot_visual.system.close_screen_saver` | `xbot.win32.screensaver.close()` | 0 / 0 | **SDK**。关闭原屏保。 保持异常清理范围。<br>签名：[1](#api-416) |
| 264 | 运行或打开<br>`system.run_or_open` | `xbot_visual.system.run_or_open` | `os.startfile(path)` | 10 / 1 | **Python**。文件、URL和可执行程序不混用，保留工作目录及参数。 |

<a id="group-30"></a>

### 30. 文本（12 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 265 | 获取文本长度<br>`text.get_text_length` | `xbot_visual.text.get_text_length` | `len(text)` | 1 / 1 | **Python**。Unicode码点、UTF-16单元和字节数并非同义。 |
| 266 | 追加新文本<br>`text.append_text_in_newline` | `xbot_visual.text.append_text_in_newline` | `text + newline + new_text` | 3 / 1 | **Python**。不要无条件新增首行或把CRLF改成LF。 |
| 267 | 截取一段文本<br>`text.sub_text` | `xbot_visual.text.sub_text` | `text[start:start + length]` | 7 / 1 | **Python**。0/1基准、负值、边界包含和越界需确认。 |
| 268 | 补齐文本至指定长度<br>`text.pad_text` | `xbot_visual.text.pad_text` | `text.ljust(width, fill)`<br>`text.rjust(width, fill)`<br>`text.center(width, fill)` | 4 / 1 | **Python**。保持填充值、宽度和长文本不截断规则。 |
| 269 | 删除文本两端的空格<br>`text.trim_text` | `xbot_visual.text.trim_text` | `text.strip(chars)`<br>`text.lstrip(chars)`<br>`text.rstrip(chars)` | 2 / 1 | **Python**。strip参数是字符集合不是子串；不要扩大清理范围。 |
| 270 | 改变文本的大小写<br>`text.change_text_case` | `xbot_visual.text.change_text_case` | `text.lower()`<br>`text.upper()`<br>`text.title()`<br>`text.swapcase()` | 2 / 1 | **Python**。中文、Unicode和首字母模式需逐项核对。 |
| 271 | 文本转数字<br>`text.text_to_number` | `xbot_visual.text.text_to_number` | `int(text)`<br>`float(text)`<br>`decimal.Decimal(text)` | 1 / 1 | **Python**。千分位、小数点、空文本和精度保持。 |
| 272 | 数字转文本<br>`text.number_to_text` | `xbot_visual.text.number_to_text` | `format(number, format_spec)` | 3 / 1 | **Python**。千位符、小数精度、科学计数和舍入不变。 |
| 273 | 列表聚合成文本<br>`text.join_list_to_text` | `xbot_visual.text.join_list_to_text` | `separator.join(items)` | 5 / 1 | **Python**。join 要求各项为字符串；其他类型按原字符串化规则预处理。None、日期和浮点不要盲目str。 |
| 274 | 文本分割成列表<br>`text.split_text_to_list` | `xbot_visual.text.split_text_to_list` | `text.split(separator)`<br>`re.split(pattern, text)` | 7 / 1 | **Python**。连续分隔、首尾空项、最大次数和捕获组不能丢。 |
| 275 | 从文本中提取内容<br>`text.extract_content_from_text` | `xbot_visual.text.extract_content_from_text` | `re.search(pattern, text)`<br>`re.findall(pattern, text)` | 5 / 1 | **Python**。捕获组、无匹配、贪婪、单值/列表/元组形状保持一致。 |
| 276 | 文本替换<br>`text.replace_content_from_text` | `xbot_visual.text.replace_content_from_text` | `text.replace(old, new, count)`<br>`re.sub(pattern, replacement, text, count=count)` | 7 / 1 | **Python**。保留次数、大小写、反向引用和转义。 |

<a id="group-31"></a>

### 31. 浏览器获取与配置（12 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 277 | 打开网页<br>`web.create` | `xbot_visual.web.create` | `xbot.web.create(url, **options)` | 12 / 1 | **SDK**。保留浏览器类型、匹配方式、页面身份、超时、Cookie域和用户配置；不要偷换活动页面。<br>签名：[1](#api-323) |
| 278 | 获取已打开的网页对象<br>`web.get` | `xbot_visual.web.get` | `web_page = xbot.web.get_active(mode=web_type)`<br>`web_page = xbot.web.get(url=url, mode=web_type, **options)`<br>`web_page = xbot.web.get(title=title, mode=web_type, **options)` | 10 / 1 | **SDK分支**。活动页、网址匹配、标题匹配按原模式三选一；拼写为 get_active；保留通配符、超时和未找到时新开页行为。<br>签名：[1](#api-325) [2](#api-324) |
| 279 | 获取网页对象列表<br>`web.get_all` | `xbot_visual.web.get_all` | `xbot.web.get_all(**options)` | 5 / 1 | **SDK**。保留浏览器类型、匹配方式、页面身份、超时、Cookie域和用户配置；不要偷换活动页面。<br>签名：[1](#api-326) |
| 280 | 获取筛选所有Cookie<br>`web.get_cookies` | `xbot_visual.web.get_cookies` | `xbot.web.get_cookies(url, **options)` | 11 / 1 | **SDK**。保留浏览器类型、匹配方式、页面身份、超时、Cookie域和用户配置；不要偷换活动页面。<br>签名：[1](#api-328) |
| 281 | 获取筛选所有Cookie<br>`web.get_cookies_v2` | `xbot_visual.web.get_cookies_v2` | `xbot.web.get_cookies_v2(**options)` | 10 / 1 | **SDK**。保留浏览器类型、匹配方式、页面身份、超时、Cookie域和用户配置；不要偷换活动页面。<br>签名：[1](#api-329) |
| 282 | 获取指定Cookie信息<br>`web.get_cookie` | `xbot_visual.web.get_cookie` | `xbot.web.get_cookie(url, **options)` | 5 / 1 | **SDK**。保留浏览器类型、匹配方式、页面身份、超时、Cookie域和用户配置；不要偷换活动页面。<br>签名：[1](#api-327) |
| 283 | 设置Cookie<br>`web.set_cookie` | `xbot_visual.web.set_cookie` | `xbot.web.set_cookie(url, **options)` | 12 / 0 | **SDK**。保留浏览器类型、匹配方式、页面身份、超时、Cookie域和用户配置；不要偷换活动页面。<br>签名：[1](#api-333) |
| 284 | 移除Cookie<br>`web.remove_cookie` | `xbot_visual.web.remove_cookie` | `xbot.web.remove_cookie(url, name, **options)` | 6 / 0 | **SDK**。保留浏览器类型、匹配方式、页面身份、超时、Cookie域和用户配置；不要偷换活动页面。<br>签名：[1](#api-332) |
| 285 | 处理下载对话框<br>`web.handle_save_dialog` | `xbot_visual.web.handle_save_dialog` | `xbot.web.handle_save_dialog(file_folder, **options)` | 14 / 1 | **SDK**。保留浏览器类型、匹配方式、页面身份、超时、Cookie域和用户配置；不要偷换活动页面。<br>签名：[1](#api-330) |
| 286 | 处理上传对话框<br>`web.handle_upload_dialog` | `xbot_visual.web.handle_upload_dialog` | `xbot.web.handle_upload_dialog(filenames, **options)` | 10 / 0 | **SDK**。保留浏览器类型、匹配方式、页面身份、超时、Cookie域和用户配置；不要偷换活动页面。<br>签名：[1](#api-331) |
| 287 | 自动处理弹框(web)<br>`web.auto_handle_popup` | `xbot_visual.web.auto_handle_popup` | `xbot.web.auto_handle_popup(handle_method="close_dialog", close_button=selector)`<br>`xbot.web.auto_handle_popup(handle_method="execute_process", element_selector=selector, process=process_name, package=__name__)` | 5 / 0 | **SDK分支**。这是持续注册；关闭模式/调用流程模式二选一。源码声明 package 参数而 API 索引省略它但正文要求包名；执行流程模式需按实际客户端签名核对。跨 iframe 不支持。<br>签名：[1](#api-321) |
| 288 | 选择浏览器用户<br>`web.set_user_environment` | `xbot_visual.web.set_user_environment` | `xbot.web.set_user_environment(mode=web_type, profile_name=profile_name, specifield_userdata=specified_userdata, user_data_dir=user_data_dir)` | 4 / 0 | **SDK**。公开参数拼写确为 specifield_userdata；原输入叫 specified_userdata；在其他浏览器操作前调用。<br>签名：[1](#api-334) |

<a id="group-32"></a>

### 32. 网页对象（15 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 289 | 关闭网页<br>`web.browser.close` | `xbot_visual.web.browser.close` | `web_page.close(**options)`<br>`xbot.web.close_all(mode=web_type, **options)` | 5 / 0 | **SDK分支**。指定页/全部页二选一；保留关闭前提示处理和 task_kill 配置。<br>签名：[1](#api-263) [2](#api-322) |
| 290 | 跳转至新网址<br>`web.browser.navigate` | `xbot_visual.web.browser.navigate` | `web_page.navigate(url, **options)`<br>`web_page.go_back(**options)`<br>`web_page.go_forward(**options)`<br>`web_page.reload(**options)` | 5 / 0 | **SDK分支**。分别对应 url/back/forward/reload；保留加载等待和 beforeunload 行为。<br>签名：[1](#api-285) [2](#api-280) [3](#api-281) [4](#api-286) |
| 291 | 停止网页加载<br>`web.browser.stop_load` | `xbot_visual.web.browser.stop_load` | `web_page.stop_load()` | 1 / 0 | **SDK**。在原网页对象上调用；保留导航模式、等待、网络过滤、弹窗处理及返回类型。<br>签名：[1](#api-290) |
| 292 | 执行JS脚本<br>`web.browser.execute_javascript` | `xbot_visual.web.browser.execute_javascript` | `web_page.execute_javascript(code, **options)` | 6 / 1 | **SDK**。在原网页对象上调用；保留导航模式、等待、网络过滤、弹窗处理及返回类型。<br>签名：[1](#api-265) |
| 293 | 鼠标滚动网页<br>`web.browser.scroll_to` | `xbot_visual.web.browser.scroll_to` | `web_page.scroll_to(**options)` | 9 / 0 | **SDK**。在原网页对象上调用；保留导航模式、等待、网络过滤、弹窗处理及返回类型。<br>签名：[1](#api-288) |
| 294 | 处理网页对话框<br>`web.browser.handle_javascript_dialog` | `xbot_visual.web.browser.handle_javascript_dialog` | `web_page.handle_javascript_dialog(**options)` | 4 / 0 | **SDK**。在原网页对象上调用；保留导航模式、等待、网络过滤、弹窗处理及返回类型。<br>签名：[1](#api-282) |
| 295 | 获取网页信息<br>`web.browser.get_details` | `xbot_visual.web.browser.get_details` | `web_page.get_url()`<br>`web_page.get_title()`<br>`web_page.get_text()`<br>`web_page.get_html()` | 2 / 1 | **SDK分支**。按原详情枚举读取，其他枚举按公开能力补齐。 不能所有详情都返回text；保持对象、值类型及空值。<br>签名：[1](#api-279) [2](#api-278) [3](#api-277) [4](#api-273) |
| 296 | 提取网页对话框内容<br>`web.browser.get_javascript_dialog_text` | `xbot_visual.web.browser.get_javascript_dialog_text` | `web_page.get_javascript_dialog_text(**options)` | 2 / 1 | **SDK**。在原网页对象上调用；保留导航模式、等待、网络过滤、弹窗处理及返回类型。<br>签名：[1](#api-274) |
| 297 | 开始监听网页请求<br>`web.browser.start_monitor_network` | `xbot_visual.web.browser.start_monitor_network` | `web_page.start_monitor_network(**options)` | 4 / 0 | **SDK**。在原网页对象上调用；保留导航模式、等待、网络过滤、弹窗处理及返回类型。<br>签名：[1](#api-289) |
| 298 | 获取网页监听结果<br>`web.browser.get_responses` | `xbot_visual.web.browser.get_responses` | `web_page.get_responses(**options)` | 4 / 1 | **SDK**。在原网页对象上调用；保留导航模式、等待、网络过滤、弹窗处理及返回类型。<br>签名：[1](#api-275) |
| 299 | 停止监听网页请求<br>`web.browser.stop_monitor_network` | `xbot_visual.web.browser.stop_monitor_network` | `web_page.stop_monitor_network()` | 1 / 0 | **SDK**。在原网页对象上调用；保留导航模式、等待、网络过滤、弹窗处理及返回类型。<br>签名：[1](#api-291) |
| 300 | IF 网页包含<br>`web.browser.contains_element_or_text` | `xbot_visual.web.browser.contains_element_or_text` | `bool(web_page.find_all(selector, timeout=0))`<br>`text in web_page.get_text()` | 4 / 0 | **SDK+Python**。元素/文本检查二选一；not_contains 分支取反。find 单个元素找不到可能抛异常，不能直接当布尔值。<br>签名：[1](#api-268) [2](#api-277) |
| 301 | IF 元素可见(web)<br>`web.browser.element_display` | `xbot_visual.web.browser.element_display` | `web_page.is_element_displayed(selector)` | 3 / 0 | **SDK**。display 直接使用；undisplay 对结果取反，保持“未显示”和“未找到”的原定义。<br>签名：[1](#api-284) |
| 302 | 获取滚动条位置<br>`web.browser.get_scroll` | `xbot_visual.web.browser.get_scroll` | `web_page.get_scroll(**options)` | 7 / 1 | **SDK**。在原网页对象上调用；保留导航模式、等待、网络过滤、弹窗处理及返回类型。<br>签名：[1](#api-276) |
| 303 | 等待网页加载完成<br>`web.browser.wait_load_completed` | `xbot_visual.web.browser.wait_load_completed` | `web_page.wait_load_completed(timeout=timeout)`<br>`web_page.stop_load()` | 3 / 0 | **SDK+Python**。默认只等待；原超时后停止加载选项需要捕获该等待的明确超时异常后 stop_load；不要每次正常加载也 stop_load。<br>签名：[1](#api-294) [2](#api-290) |

<a id="group-33"></a>

### 33. 网页元素（21 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 304 | 点击元素(web)<br>`web.element.click` | `xbot_visual.web.element.click` | `web_element.click(**options)`<br>`web_element.dblclick(**options)` | 13 / 0 | **SDK分支**。web_page.find_by_xpath(xpath).click(...)；双击按原clicks选择dblclick。 click/dbclick 二选一；原 simulate 改为 simulative、null 按键映射 none。simulate→simulative；保留button、keys、move_mouse、anchor、偏移、delay_after与lookup timeout。<br>签名：[1](#api-298) [2](#api-300) |
| 305 | 鼠标悬停在元素上(web)<br>`web.element.hover` | `xbot_visual.web.element.hover` | `web_element.hover(**options)` | 9 / 0 | **SDK**。先按原范围取得元素；保留simulate→simulative、按键、偏移、延迟、超时、iframe和父元素。<br>签名：[1](#api-311) |
| 306 | 填写输入框(web)<br>`web.element.input` | `xbot_visual.web.element.input` | `web_element.input(text, **options)`<br>`web_element.clipboard_input(text, **options)` | 19 / 0 | **SDK分支**。按原剪贴板和模拟输入模式选择API。 原 simulate 改为 simulative；剪贴板分支使用 clipboard_input，逐一绑定该方法支持的参数。保持append、hotkey、IME、click_before_input、输入验证、重试与delay_after，不只传text。<br>签名：[1](#api-312) [2](#api-299) |
| 307 | 设置复选框(web)<br>`web.element.check` | `xbot_visual.web.element.check` | `web_element.check(**options)` | 5 / 0 | **SDK**。先按原范围取得元素；保留simulate→simulative、按键、偏移、延迟、超时、iframe和父元素。<br>签名：[1](#api-295) |
| 308 | 设置下拉框(web)<br>`web.element.select` | `xbot_visual.web.element.select` | `web_element.select(item, **options)` | 7 / 0 | **SDK**。先按原范围取得元素；保留simulate→simulative、按键、偏移、延迟、超时、iframe和父元素。<br>签名：[1](#api-317) |
| 309 | 填写密码框(web)<br>`web.element.input_password` | `xbot_visual.web.element.input_password` | `web_element.input(password, **options)`<br>`web_element.clipboard_input(password, **options)` | 16 / 0 | **SDK分支**。原加密密码通过平台正规解密语义提供；按模拟/剪贴板方式选择；不可把密文当明文直接输入。<br>签名：[1](#api-312) [2](#api-299) |
| 310 | 设置元素值(web)<br>`web.element.set_value` | `xbot_visual.web.element.set_value` | `web_element.set_value(value)` | 4 / 0 | **SDK**。先按原范围取得元素；保留simulate→simulative、按键、偏移、延迟、超时、iframe和父元素。<br>签名：[1](#api-319) |
| 311 | 设置元素属性(web)<br>`web.element.set_attribute` | `xbot_visual.web.element.set_attribute` | `web_element.set_attribute(name, value)` | 5 / 0 | **SDK**。先按原范围取得元素；保留simulate→simulative、按键、偏移、延迟、超时、iframe和父元素。<br>签名：[1](#api-318) |
| 312 | 等待元素(web)<br>`web.element.wait` | `xbot_visual.web.element.wait` | `web_page.wait_appear(selector_or_element, **options)`<br>`web_page.wait_disappear(selector_or_element, **options)` | 5 / 1 | **SDK分支**。按原出现/消失模式等待。 保持wait_all、超时返回/抛错和查找范围。<br>签名：[1](#api-292) [2](#api-293) |
| 313 | 获取元素信息(web)<br>`web.element.get_details` | `xbot_visual.web.element.get_details` | `web_element.get_text()`<br>`web_element.get_html()`<br>`web_element.get_value()`<br>`web_element.get_attribute(attribute_name)`<br>`web_element.get_bounding(**options)` | 8 / 1 | **SDK分支**。text/html/value/href/other/bound 按原模式选择；href 是 get_attribute("href")；保留坐标参照系。<br>签名：[1](#api-309) [2](#api-307) [3](#api-310) [4](#api-305) [5](#api-306) |
| 314 | 获取元素位置(web)<br>`web.element.get_bounding` | `xbot_visual.web.element.get_bounding` | `web_element.get_bounding(**options)` | 5 / 1 | **SDK**。先按原范围取得元素；保留simulate→simulative、按键、偏移、延迟、超时、iframe和父元素。<br>签名：[1](#api-306) |
| 315 | 获取元素对象(web)<br>`web.element.get_element` | `xbot_visual.web.element.get_element` | `web_page.find(selector, **options)`<br>`web_page.find_by_xpath(xpath_selector, **options)`<br>`web_page.find_by_css(css_selector, **options)` | 8 / 1 | **SDK分支**。按原元素库/XPath/CSS和父范围查找。 XPath不是元素库名称；iframe/Shadow DOM须保留原定位路径。<br>签名：[1](#api-267) [2](#api-272) [3](#api-271) |
| 316 | 获取相似元素列表(web)<br>`web.element.get_all_elements` | `xbot_visual.web.element.get_all_elements` | `elements = web_page.find_all(selector, **options)`<br>`elements = web_page.find_all_by_css(css_selector, **options)`<br>`elements = web_page.find_all_by_xpath(xpath_selector, **options)` | 12 / 2 | **SDK+Python**。选择一种定位方式；原 operation=text/value/href/html/attr 时再逐元素调用对应读取方法，不可直接返回元素列表冒充文本列表。<br>签名：[1](#api-268) [2](#api-269) [3](#api-270) |
| 317 | 网页截图<br>`web.element.screenshot` | `xbot_visual.web.element.screenshot` | `web_element.screenshot(**options)`<br>`web_page.screenshot(folder_path, **options)` | 11 / 1 | **SDK分支**。Element 对应元素截图；ViewPort/Whole 用网页对象截图并设置 full_size；按实际签名传路径和文件名。<br>签名：[1](#api-316) [2](#api-287) |
| 318 | 批量数据抓取<br>`web.element.data_scraping` | `xbot_visual.web.element.data_scraping` | `web_page.extract_table(table_selector, **options)`<br>`web_element.extract_table()` | 13 / 1 | **SDK分支**。仅在原抓取规则可表达时转换；多页/翻页需保留完整状态机。 表头、多列规则、去重、空行、分页、输出二维形状不能省略。<br>签名：[1](#api-266) [2](#api-303) |
| 319 | 循环相似元素(web)<br>`web.element.foreach_element` | `xbot_visual.web.element.iter_all_elements` | `for web_element in web_page.find_all(selector, **options): ...` | 9 / 2 | **SDK+Python**。原输出可为元素/属性值；按 operation 调用读取方法，并保留迭代顺序、范围与位置输出。<br>签名：[1](#api-268) |
| 320 | 拖拽元素(web)<br>`web.element.drag_to` | `xbot_visual.web.element.drag_to` | `web_element.drag_to(**options)` | 17 / 0 | **SDK**。先按原范围取得元素；保留simulate→simulative、按键、偏移、延迟、超时、iframe和父元素。<br>签名：[1](#api-302) |
| 321 | 获取下拉框选项(web)<br>`web.element.get_select_item` | `xbot_visual.web.element.get_select_item` | `web_element.get_selected_item()`<br>`web_element.get_all_select_items()` | 4 / 1 | **SDK分支**。按原选中项/所有项模式调用。 单选/多选、文本/值/索引输出需核对。<br>签名：[1](#api-308) [2](#api-304) |
| 322 | 获取关联元素(web)<br>`web.element.get_associated_elements` | `xbot_visual.web.element.get_associated_elements` | `web_element.parent()`<br>`web_element.children()`<br>`web_element.child_at(index)`<br>`web_element.previous_sibling()`<br>`web_element.next_sibling()` | 7 / 1 | **SDK分支**。父、全部子、指定位置子、上一个/下一个相邻元素按模式选择；子元素位置从 0 开始。<br>签名：[1](#api-314) [2](#api-297) [3](#api-296) [4](#api-315) [5](#api-313) |
| 323 | 上传文件<br>`web.element.upload` | `xbot_visual.web.element.upload` | `web_element.upload(file_names, **options)` | 10 / 0 | **SDK**。先按原范围取得元素；保留simulate→simulative、按键、偏移、延迟、超时、iframe和父元素。<br>签名：[1](#api-320) |
| 324 | 下载文件<br>`web.element.download` | `xbot_visual.web.element.download` | `web_element.download(file_folder, **options)` | 16 / 1 | **SDK**。先按原范围取得元素；保留simulate→simulative、按键、偏移、延迟、超时、iframe和父元素。<br>签名：[1](#api-301) |

<a id="group-34"></a>

### 34. HTTP 与验证码（10 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 325 | Http 请求<br>`web_service.http_request` | `xbot_visual.web_service.http_request` | `xbot.request.send(method, url, **options)` | 19 / 1 | **SDK**。按原请求配置调用并规范原响应形状。 重定向、Cookie、TLS、超时、文本/二进制必须等价。<br>签名：[1](#api-257) |
| 326 | Http 下载<br>`web_service.http_download` | `xbot_visual.web_service.http_download` | `xbot.request.download(url, save_filename, **options)` | 14 / 1 | **SDK**。按原URL和完整保存路径下载。 保持连接超时、完成超时、覆盖、自动文件名与返回路径。<br>签名：[1](#api-256) |
| 327 | 钉钉群通知<br>`web_service.send_dingtalk_msg` | `xbot_visual.web_service.send_dingtalk_msg` | `response = xbot.request.send("POST", webhook_url, headers=headers, body=body)` | 8 / 0 | **SDK+HTTP**。钉钉机器人 Webhook 的 HTTP 组合方案；按原消息类型、签名/时间戳、@、附件上传构造 JSON 请求体并校验平台响应业务码；不是同名 SDK 直接替换。<br>签名：[1](#api-257) |
| 328 | 企业微信群通知<br>`web_service.send_wxwork_msg` | `xbot_visual.web_service.send_wxwork_msg` | `response = xbot.request.send("POST", webhook_url, headers=headers, body=body)` | 8 / 0 | **SDK+HTTP**。企业微信机器人 Webhook 的 HTTP 组合方案；按原消息类型、签名/时间戳、@、附件上传构造 JSON 请求体并校验平台响应业务码；不是同名 SDK 直接替换。<br>签名：[1](#api-257) |
| 329 | 飞书群通知<br>`web_service.send_feishu_msg` | `xbot_visual.web_service.send_feishu_msg` | `response = xbot.request.send("POST", webhook_url, headers=headers, body=body)` | 9 / 0 | **SDK+HTTP**。飞书机器人 Webhook 的 HTTP 组合方案；按原消息类型、签名/时间戳、@、附件上传构造 JSON 请求体并校验平台响应业务码；不是同名 SDK 直接替换。<br>签名：[1](#api-257) |
| 330 | Http 请求<br>`web_service.rest_request` | `xbot_visual.web_service.rest_request` | `web_page.http_request(url, **options)`<br>`xbot.request.send(method, url, **options)` | 10 / 1 | **SDK分支**。send_by_web=True走原page.http_request；否则按原请求语义使用xbot.request.send。 保持登录态、完整请求头、body、编码、状态码、保存文件和响应形状。<br>签名：[1](#api-283) [2](#api-257) |
| 331 | Http 下载<br>`web_service.download` | `xbot_visual.web_service.download` | `xbot.request.download(url, save_filename, **options)`<br>`web_page.dowload_url(url, file_folder, **options)` | 8 / 1 | **SDK分支**。按send_by_web分支下载；SDK方法实际拼写为dowload_url。 不要擅自纠正为不存在的download_url；保持登录态、完成等待和命名。<br>签名：[1](#api-256) [2](#api-264) |
| 332 | 验证码识别<br>`web_service.captcha` | `xbot_visual.web_service.captcha` | `engine.ttshitucaptcha(thirdPartyCode, typeid, base64_image, **options)` | 23 / 1 | **SDK**。在原授权识别服务下保持原引擎、图像来源和验证码类型。 不更换提供方，不把识别结果当作已提交验证。<br>签名：[1](#api-62) |
| 333 | 字符/计算验证码<br>`web_service.cloud_captcha` | `xbot_visual.web_service.cloud_captch` | `engine.cloud_captcha(channel, model, base64_image)` | 9 / 1 | **SDK**。按原引擎、图像来源和超时识别。 方法名与Flow拼写不同，保持原响应和配额失败。<br>签名：[1](#api-55) |
| 334 | 验证码识别<br>`web_service.captcha_paid` | `xbot_visual.web_service.captcha` | `engine.ttshitucaptcha(thirdPartyCode, typeid, base64_image, **options)` | 28 / 1 | **SDK**。在原授权识别服务下保持原引擎、图像来源和验证码类型。 不更换提供方，不把识别结果当作已提交验证。<br>签名：[1](#api-62) |

<a id="group-35"></a>

### 35. 鼠标键盘（9 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 335 | 开启模拟真人操作<br>`win32.manual_motion_on` | `xbot_visual.win32.manual_motion_on` | `xbot.win32.manual_motion_on(**options)` | 5 / 0 | **SDK**。保持目标窗口、物理/模拟输入、DPI坐标、按键、鼠标按钮、偏移和动作延迟。<br>签名：[1](#api-406) |
| 336 | 结束模拟真人操作<br>`win32.manual_motion_off` | `xbot_visual.win32.manual_motion_off` | `xbot.win32.manual_motion_off()` | 0 / 0 | **SDK**。保持目标窗口、物理/模拟输入、DPI坐标、按键、鼠标按钮、偏移和动作延迟。<br>签名：[1](#api-405) |
| 337 | 最小化所有窗口<br>`win32.minimize_all` | `xbot_visual.win32.minimize_all` | `xbot.win32.minimize_all()` | 0 / 0 | **SDK**。保持目标窗口、物理/模拟输入、DPI坐标、按键、鼠标按钮、偏移和动作延迟。<br>签名：[1](#api-407) |
| 338 | 移动鼠标<br>`win32.move_mouse` | `xbot_visual.win32.move_mouse` | `xbot.win32.mouse_move(point_x, point_y, **options)`<br>`xbot.win32.mouse_move_by_anchor(rectangle, **options)` | 5 / 0 | **SDK分支**。按原绝对点/锚点模式移动。 保留DPI、速度、目标窗口和偏移。<br>签名：[1](#api-410) [2](#api-411) |
| 339 | 键盘输入<br>`win32.send_keys` | `xbot_visual.win32.send_keys` | `xbot.win32.send_keys(**options)` | 6 / 0 | **SDK**。保持目标窗口、物理/模拟输入、DPI坐标、按键、鼠标按钮、偏移和动作延迟。<br>签名：[1](#api-421) |
| 340 | 鼠标点击<br>`win32.click_mouse` | `xbot_visual.win32.click_mouse` | `xbot.win32.mouse_click(**options)`<br>`xbot.win32.mouse_click_by_anchor(rectangle, **options)` | 10 / 0 | **SDK分支**。按原点/锚点、单双击与按钮执行。 保留按键、移动速度、延迟和相对坐标。<br>签名：[1](#api-408) [2](#api-409) |
| 341 | 滚动鼠标滚轮<br>`win32.wheel_mouse` | `xbot_visual.win32.wheel_mouse` | `xbot.win32.mouse_wheel(**options)` | 9 / 0 | **SDK**。必要时先按原指定位置移动，再滚动。 保持方向、滚动量、次数和焦点，不省略原point定位。<br>签名：[1](#api-412) |
| 342 | 获取鼠标当前位置<br>`win32.get_mouse_position` | `xbot_visual.win32.get_mouse_position` | `xbot.win32.get_mouse_position(**options)` | 1 / 2 | **SDK**。保持目标窗口、物理/模拟输入、DPI坐标、按键、鼠标按钮、偏移和动作延迟。<br>签名：[1](#api-392) |
| 343 | 获取选中文本<br>`win32.get_selected_text` | `xbot_visual.win32.get_selected_text` | `xbot.win32.get_selected_text(**options)` | 1 / 1 | **SDK**。保持目标窗口、物理/模拟输入、DPI坐标、按键、鼠标按钮、偏移和动作延迟。<br>签名：[1](#api-393) |

<a id="group-36"></a>

### 36. Windows 元素（17 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 344 | 获取元素对象(win)<br>`win32.element.get_element` | `xbot_visual.win32.element.get_element` | `window.find(selector, **options)` | 5 / 1 | **SDK**。在原窗口范围查找控件。 保留后端、元素库、timeout和多匹配策略。<br>签名：[1](#api-360) |
| 345 | 获取相似元素列表(win)<br>`win32.element.get_all_elements` | `xbot_visual.win32.element.get_all_elements` | `elements = window.find_all(selector, timeout=timeout)` | 6 / 2 | **SDK+Python**。原 operation=text/value/attr 时逐元素读取；原输出计数则使用 len(elements)，保留原列表及计数输出形状。<br>签名：[1](#api-361) [2](#api-346) [3](#api-347) [4](#api-343) |
| 346 | 点击元素(win)<br>`win32.element.click` | `xbot_visual.win32.element.click` | `win_element.click(**options)`<br>`win_element.dblclick(**options)` | 13 / 0 | **SDK分支**。click/dbclick 二选一；simulate→simulative、null→none；双击未声明 button/keys，不可转发该两项。<br>签名：[1](#api-338) [2](#api-340) |
| 347 | 填写输入框(win)<br>`win32.element.input` | `xbot_visual.win32.element.input` | `win_element.input(text, **options)`<br>`win_element.clipboard_input(text, **options)` | 18 / 0 | **SDK分支**。模拟/自动接口输入使用 input 并绑定 simulative，剪贴板使用 clipboard_input；保留 append、点击/焦点与热键；密码要使用平台正规解密语义。<br>签名：[1](#api-349) [2](#api-339) |
| 348 | 鼠标悬停在元素上(win)<br>`win32.element.hover` | `xbot_visual.win32.element.hover` | `win_element.hover(**options)` | 8 / 0 | **SDK**。先取得原窗口中的控件；保持UIA/SAP等实际后端、动作模式、坐标与返回值。<br>签名：[1](#api-348) |
| 349 | 设置复选框(win)<br>`win32.element.check` | `xbot_visual.win32.element.check` | `win_element.check(**options)` | 5 / 0 | **SDK**。先取得原窗口中的控件；保持UIA/SAP等实际后端、动作模式、坐标与返回值。<br>签名：[1](#api-335) |
| 350 | 设置下拉框(win)<br>`win32.element.select` | `xbot_visual.win32.element.select` | `win_element.select(item, **options)` | 7 / 0 | **SDK**。先取得原窗口中的控件；保持UIA/SAP等实际后端、动作模式、坐标与返回值。<br>签名：[1](#api-354) |
| 351 | 填写密码框(win)<br>`win32.element.input_password` | `xbot_visual.win32.element.input_password` | `win_element.input(text, **options)`<br>`win_element.clipboard_input(text, **options)` | 15 / 0 | **SDK分支**。模拟/自动接口输入使用 input 并绑定 simulative，剪贴板使用 clipboard_input；保留 append、点击/焦点与热键；密码要使用平台正规解密语义。<br>签名：[1](#api-349) [2](#api-339) |
| 352 | 设置元素值(win)<br>`win32.element.set_value` | `xbot_visual.win32.element.set_value` | `win_element.set_value(value)` | 4 / 0 | **SDK**。先取得原窗口中的控件；保持UIA/SAP等实际后端、动作模式、坐标与返回值。<br>签名：[1](#api-355) |
| 353 | 获取元素信息(win)<br>`win32.element.get_details` | `xbot_visual.win32.element.get_details` | `win_element.get_text()`<br>`win_element.get_value()`<br>`win_element.get_attribute(attribute_name)`<br>`win_element.get_bounding(**options)` | 7 / 1 | **SDK分支**。text/value/other/bound 按原模式选择；保留 relative_to 和 to96dpi。<br>签名：[1](#api-346) [2](#api-347) [3](#api-343) [4](#api-344) |
| 354 | 获取元素位置(win)<br>`win32.element.get_bounding` | `xbot_visual.win32.element.get_bounding` | `win_element.get_bounding(**options)` | 5 / 1 | **SDK**。先取得原窗口中的控件；保持UIA/SAP等实际后端、动作模式、坐标与返回值。<br>签名：[1](#api-344) |
| 355 | 等待元素(win)<br>`win32.element.wait` | `xbot_visual.win32.element.wait` | `window.wait_appear(selector_or_element, **options)`<br>`window.wait_disappear(selector_or_element, **options)` | 5 / 1 | **SDK分支**。按原条件等待。 保持超时、全选与返回规则。<br>签名：[1](#api-368) [2](#api-370) |
| 356 | 循环相似元素(win)<br>`win32.element.foreach_element` | `xbot_visual.win32.element.iter_all_elements` | `for index, win_element in enumerate(elements[start:end_exclusive], start=start): ...` | 8 / 2 | **SDK+Python**。elements=window.find_all(selector, timeout=timeout)；先换算 loop_end_index=-1 与闭区间，按 operation 读取值并保留 output_with_index。<br>签名：[1](#api-361) [2](#api-346) [3](#api-347) [4](#api-343) |
| 357 | 拖拽元素(win)<br>`win32.element.drag_to` | `xbot_visual.win32.element.drag_to` | `win_element.drag_to(**options)` | 17 / 0 | **SDK**。先取得原窗口中的控件；保持UIA/SAP等实际后端、动作模式、坐标与返回值。<br>签名：[1](#api-341) |
| 358 | 元素截图(win)<br>`win32.element.screenshot` | `xbot_visual.win32.element.screenshot` | `win_element.screenshot(folder_path, **options)` | 8 / 1 | **SDK**。先取得原窗口中的控件；保持UIA/SAP等实际后端、动作模式、坐标与返回值。<br>签名：[1](#api-353) |
| 359 | 获取下拉框选项(win)<br>`win32.element.get_select_item` | `xbot_visual.win32.element.get_select_item` | `win_element.get_selected_item()`<br>`win_element.get_all_select_items()` | 4 / 1 | **SDK分支**。按原选中项/所有项方式读取。 保留输出形状和索引。<br>签名：[1](#api-345) [2](#api-342) |
| 360 | 获取关联元素(win)<br>`win32.element.get_associated_elements` | `xbot_visual.win32.element.get_associated_elements` | `win_element.parent()`<br>`win_element.children()`<br>`win_element.child_at(index)`<br>`win_element.previous_sibling()`<br>`win_element.next_sibling()` | 7 / 1 | **SDK分支**。父、全部子、指定位置子、上一个/下一个相邻元素按模式选择；子元素位置从 0 开始。<br>签名：[1](#api-351) [2](#api-337) [3](#api-336) [4](#api-352) [5](#api-350) |

<a id="group-37"></a>

### 37. Windows 窗口（12 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 361 | 获取窗口对象<br>`win32.window.get_window` | `xbot_visual.win32.window.get` | `xbot.win32.get(**options)`<br>`xbot.win32.get_active(**options)`<br>`xbot.win32.get_by_handle(**options)`<br>`xbot.win32.get_by_selector(**options)` | 7 / 1 | **SDK分支**。按原标题/活动/句柄/选择器获取方式选择。 保留标题/类名/进程/句柄匹配和多匹配行为。<br>签名：[1](#api-386) [2](#api-387) [3](#api-388) [4](#api-389) |
| 362 | 获取窗口对象列表<br>`win32.window.get_window_list` | `xbot_visual.win32.window.get_list` | `xbot.win32.get_list(**options)` | 2 / 1 | **SDK**。按原标题和通配符模式枚举全部匹配窗口。 保持timeout、空结果行为和返回顺序；不能使用单窗口get替代。<br>签名：[1](#api-391) |
| 363 | 获取窗口信息<br>`win32.window.get_details` | `xbot_visual.win32.window.get_details` | `window.get_detail(operation)` | 9 / 1 | **SDK**。按原属性枚举读取。 保持坐标、大小、标题、状态和输出类型。<br>签名：[1](#api-362) |
| 364 | 设置窗口状态<br>`win32.window.set_state` | `xbot_visual.win32.window.set_state` | `window.set_state(flag)` | 9 / 0 | **SDK**。窗口获取不是活动窗口的同义词；保持句柄/标题/类名匹配、多窗口选择、等待与状态枚举。<br>签名：[1](#api-367) |
| 365 | 设置窗口是否显示<br>`win32.window.set_visibility` | `xbot_visual.win32.window.set_visibility` | `window.set_state("show")`<br>`window.set_state("hide")` | 9 / 0 | **SDK**。按原可见性二选一；set_state 的公开枚举已包含 show/hide。<br>签名：[1](#api-367) |
| 366 | 激活软件窗口<br>`win32.window.activate` | `xbot_visual.win32.window.activate` | `window.activate()` | 8 / 0 | **SDK**。窗口获取不是活动窗口的同义词；保持句柄/标题/类名匹配、多窗口选择、等待与状态枚举。<br>签名：[1](#api-356) |
| 367 | 关闭软件窗口<br>`win32.window.close` | `xbot_visual.win32.window.close` | `window.close()` | 8 / 0 | **SDK**。窗口获取不是活动窗口的同义词；保持句柄/标题/类名匹配、多窗口选择、等待与状态枚举。<br>签名：[1](#api-358) |
| 368 | 移动窗口位置<br>`win32.window.move` | `xbot_visual.win32.window.move` | `window.move(**options)` | 10 / 0 | **SDK**。窗口获取不是活动窗口的同义词；保持句柄/标题/类名匹配、多窗口选择、等待与状态枚举。<br>签名：[1](#api-363) |
| 369 | 调整窗口大小<br>`win32.window.resize` | `xbot_visual.win32.window.resize` | `window.resize(**options)` | 10 / 0 | **SDK**。窗口获取不是活动窗口的同义词；保持句柄/标题/类名匹配、多窗口选择、等待与状态枚举。<br>签名：[1](#api-365) |
| 370 | IF 窗口包含<br>`win32.window.contains_element` | `xbot_visual.win32.window.contains_element` | `window.contains_element(selector)` | 3 / 0 | **SDK**。窗口获取不是活动窗口的同义词；保持句柄/标题/类名匹配、多窗口选择、等待与状态枚举。<br>签名：[1](#api-359) |
| 371 | IF 窗口存在<br>`win32.window.exists` | `xbot_visual.win32.window.exists` | `xbot.win32.exists(window)` | 9 / 0 | **SDK**。按原选择器或窗口条件检查。 不吞掉非未找到异常。<br>签名：[1](#api-385) |
| 372 | 等待窗口<br>`win32.window.wait_window` | `xbot_visual.win32.window.wait_window` | `xbot.win32.get(title=title, class_name=class_name, timeout=timeout)`<br>`window.wait_close(timeout=timeout)`<br>`window.wait_focus(timeout=timeout)`<br>`window.wait_focusout(timeout=timeout)` | 10 / 1 | **SDK分支**。分别对应出现、消失、激活、未激活；先按原匹配条件取得同一个目标窗口，统一原返回/超时规则。<br>签名：[1](#api-386) [2](#api-369) [3](#api-371) [4](#api-372) |

<a id="group-38"></a>

### 38. Word（15 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 373 | 打开/新建Word<br>`word.launch` | `xbot_visual.word.launch` | `xbot.word.create(**options)`<br>`xbot.word.open(file_name, **options)` | 7 / 1 | **SDK分支**。按原新建/打开模式选择；driver_way→kind，isvisible→visible。 保持Office/WPS/auto_check、密码、初始文件与返回document。<br>签名：[1](#api-433) [2](#api-434) |
| 374 | 保存Word<br>`word.save` | `xbot_visual.word.save` | `document.save()`<br>`document.save_as(filename)` | 5 / 0 | **SDK分支**。save/saveas 二选一；保存不自动关闭。<br>签名：[1](#api-431) [2](#api-432) |
| 375 | 关闭Word<br>`word.close` | `xbot_visual.word.close` | `document.close()` | 7 / 0 | **SDK+Python**。按原保存策略先 save/save_as；原 close_all 不在通用文档接口中，需相同 Office/WPS 驱动的公开应用能力，不能用当前一个 close 代替全部关闭。<br>签名：[1](#api-424) [2](#api-431) [3](#api-432) |
| 376 | 读取Word文本<br>`word.read_text_from_document` | `xbot_visual.word.read_text_from_document` | `document.get_selection().read_text()` | 2 / 1 | **SDK**。已对应选区读取。原 entire_document 需要先通过具体 Office/WPS 驱动公开能力选中整份正文，通用 BaseSelection 没有已核对的全选/全文 API，不能把现有选区当整篇。<br>签名：[1](#api-426) [2](#api-440) |
| 377 | 写入文本至Word中<br>`word.write_text_to_document` | `xbot_visual.word.write_text_to_document` | `document.get_selection()`<br>`selection.write_text(text, text_format, **options)` | 4 / 0 | **SDK分支**。在原选区和光标位置按原格式写入。 保持text_format、newline、替换/插入和段落格式。<br>签名：[1](#api-426) [2](#api-442) |
| 378 | Word导出PDF<br>`word.export_to_pdf` | `xbot_visual.word.export_to_pdf` | `document.export_to_pdf(pdf_name)` | 6 / 0 | **SDK**。可对应整份 PDF 导出；当前通用签名未声明原页码/当前页/选区参数，范围导出需核对具体 Office/WPS 驱动，不能默默导出全部。<br>签名：[1](#api-425) |
| 379 | 定位Word光标<br>`word.locate_cursor` | `xbot_visual.word.locate_cursor` | `document.locate_cursor_to_bookmark(bookmark_name, **options)`<br>`selection.locate_cursor_to_document(**options)`<br>`selection.locate_cursor_to_text(text_content, **options)` | 9 / 0 | **SDK分支**。按原文档/书签/文本定位模式选择。 保持匹配次数、前后位置、从头查找与光标选择范围。<br>签名：[1](#api-429) [2](#api-437) [3](#api-438) |
| 380 | 移动Word光标<br>`word.move_cursor` | `xbot_visual.word.move_cursor` | `selection.move_cursor(move_direction, move_count, **options)` | 4 / 0 | **SDK**。保持原Office/WPS驱动、光标/选区、格式、页码、表格和保存策略，先从document.get_selection取得原选区。<br>签名：[1](#api-439) |
| 381 | 替换Word文本<br>`word.replace_text` | `xbot_visual.word.replace_text` | `selection.replace_text(search_text, replace_text, **options)` | 5 / 1 | **SDK**。保持原Office/WPS驱动、光标/选区、格式、页码、表格和保存策略，先从document.get_selection取得原选区。<br>签名：[1](#api-441) |
| 382 | 读取Word表格<br>`word.read_table_from_document` | `xbot_visual.word.read_table_from_document` | `document.read_table_from_document(find_way, table_index, table_content)` | 4 / 1 | **SDK**。保持原Office/WPS驱动、光标/选区、格式、页码、表格和保存策略，先从document.get_selection取得原选区。<br>签名：[1](#api-430) |
| 383 | 插入Word表格<br>`word.insert_table` | `xbot_visual.word.insert_table` | `document.insert_table(table_data, table_data_format, **options)` | 5 / 0 | **SDK**。保持原Office/WPS驱动、光标/选区、格式、页码、表格和保存策略，先从document.get_selection取得原选区。<br>签名：[1](#api-428) |
| 384 | Word插入图片<br>`word.insert_picture` | `xbot_visual.word.insert_picture` | `selection.insert_picture(image_source, image_path, image_scale, **options)` | 5 / 0 | **SDK**。保持原Office/WPS驱动、光标/选区、格式、页码、表格和保存策略，先从document.get_selection取得原选区。<br>签名：[1](#api-436) |
| 385 | Word插入超链接<br>`word.insert_hyperlink` | `xbot_visual.word.insert_hyperlink` | `document.insert_hyperlink(text, hyperlink_url, **options)` | 4 / 0 | **SDK**。保持原Office/WPS驱动、光标/选区、格式、页码、表格和保存策略，先从document.get_selection取得原选区。<br>签名：[1](#api-427) |
| 386 | 拷贝Word内容<br>`word.copy` | `xbot_visual.word.copy` | `selection.copy()` | 1 / 0 | **SDK**。保持原Office/WPS驱动、光标/选区、格式、页码、表格和保存策略，先从document.get_selection取得原选区。<br>签名：[1](#api-435) |
| 387 | 粘贴Word内容<br>`word.paste` | `xbot_visual.word.paste` | —；未确认公开等价接口 | 1 / 0 | **待补接口**。公开 BaseSelection/文档 API 中未找到 paste。前台聚焦并发送粘贴快捷键可作依赖焦点的组合方案，但不能保证 Word/WPS 的后台粘贴、格式和选区语义；不虚构 selection.paste()。 |

<a id="group-39"></a>

### 39. 条件与循环（14 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 388 | IF 条件<br>`workflow.if` | `xbot_visual.workflow.test` | `if condition: ...` | 4 / 0 | **Python**。不能一律翻成==；保持大小写、自动类型转换和空值规则。 |
| 389 | Else IF<br>`workflow.elseif` | `xbot_visual.workflow.test` | `elif condition: ...` | 4 / 0 | **Python**。不能一律翻成==；保持大小写、自动类型转换和空值规则。 |
| 390 | IF 多条件<br>`workflow.multiple_conditions_if` | `xbot_visual.workflow.multiconditional_judgment` | `if (a and b) or c: ...` | 2 / 0 | **Python**。不随意改变条件求值顺序。 |
| 391 | Else<br>`workflow.else` | —（未定义） | `else: ...` | 0 / 0 | **Python**。Python 条件分支。 |
| 392 | Else IF 多条件<br>`workflow.multiple_conditions_elseif` | `xbot_visual.workflow.multiconditional_judgment` | `elif (a and b) or c: ...` | 2 / 0 | **Python**。不随意改变条件求值顺序。 |
| 393 | End IF<br>`workflow.endif` | —（未定义） | `通过缩进结束 if/elif/else` | 0 / 0 | **Python**。没有对应函数调用。 |
| 394 | For次数循环<br>`workflow.for` | `xbot_visual.workflow.range_iterator` | `for index in range(start, stop + (1 if step > 0 else -1), step): ...` | 3 / 1 | **Python**。先验证step非零、整数转换、负步长和起止方向；原stop语义必须先核实。 |
| 395 | While条件循环<br>`workflow.while` | `xbot_visual.workflow.test` | `while condition: ...` | 4 / 0 | **Python**。不能一律翻成==；保持大小写、自动类型转换和空值规则。 |
| 396 | ForEach列表循环<br>`workflow.forin` | `xbot_visual.workflow.list_iterator` | `for index, value in enumerate(items[start:end_exclusive], start=start): ...` | 4 / 2 | **Python**。保留-1哨兵、负索引、闭区间与输出的原始位置，不是简单enumerate全列表。 |
| 397 | 继续下一次循环<br>`workflow.continue` | —（未定义） | `continue` | 0 / 0 | **Python**。在对应的最近一层循环中继续。 |
| 398 | 退出循环<br>`workflow.break` | —（未定义） | `break` | 0 / 0 | **Python**。只退出对应的最近一层循环。 |
| 399 | 循环结束标记<br>`workflow.endloop` | —（未定义） | `通过缩进结束循环` | 0 / 0 | **Python**。没有对应函数调用。 |
| 400 | 无限循环<br>`workflow.infinite_loop` | —（未定义） | `while True: ...` | 0 / 1 | **Python**。保留原退出和停止条件；非空循环体。 |
| 401 | ForEach字典循环<br>`workflow.loop_dict` | `xbot_visual.workflow.dict_iterator` | `for key, value in mapping.items(): ...` | 1 / 2 | **Python**。保留顺序、键值输出形状和迭代期间修改行为。 |

<a id="group-40"></a>

### 40. 压缩解压（2 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 402 | 压缩文件/文件夹<br>`xzip.zip` | `xbot_visual.xzip.zip` | `xbot.xzip.zip(file_folder_path, zip_file_path, **options)` | 4 / 0 | **SDK**。完整路径与密码按SDK签名传递；新建专属文件夹是上层逻辑，不能将不存在的参数直接传给SDK。<br>签名：[1](#api-444) |
| 403 | 解压文件/文件夹<br>`xzip.unzip` | `xbot_visual.xzip.unzip` | `xbot.xzip.unzip(zip_file_path, unzip_dir_path, **options)` | 4 / 1 | **SDK**。完整路径与密码按SDK签名传递；新建专属文件夹是上层逻辑，不能将不存在的参数直接传给SDK。<br>签名：[1](#api-443) |

<a id="group-41"></a>

### 41. AI、魔法指令与工作流（9 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 404 | AI大语言模型<br>`chatgpt.completions` | `xbot_visual.chatgpt.completions` | `result = xbot.chatgpt.ask(question, timeout=timeout)`<br>`result = engine.chatgpt_completions(provider, model, question, **options)` | 11 / 1 | **SDK分支**。简单问答可用 ask；原 provider/model/knowledge/images/prompt 等配置要完整保留时使用 ShadowBot 实例方法；摘要/提取/翻译/分析/润色需保留原模板、长度与输出约定。<br>签名：[1](#api-82) [2](#api-18) |
| 405 | 魔法指令<br>`dynamic.magic` | `""` | —；迁移实际生成代码 | 0 / 0 | **生成期**。原 function 为空字符串；这是根据描述生成指令的设计期入口。应迁移实际生成的 Python 业务代码，没有统一 xbot.magic 运行方法。 |
| 406 | 影刀AI Power<br>`ai.power` | `xbot_visual.chatgpt.ai_power` | —；未确认公开等价接口 | 3 / 1 | **待补接口**。未核对到 AI Power/AI 工作流调用的公开 xbot 等价方法；普通 xbot.chatgpt.ask 不保留平台工作流、输入输出和任务身份，不能作为等价替换。 |
| 407 | 自定义AI工作流<br>`ai.workflow.intergration` | `xbot_visual.ai_power.run_flow` | —；未确认公开等价接口 | 0 / 0 | **待补接口**。未核对到 AI Power/AI 工作流调用的公开 xbot 等价方法；普通 xbot.chatgpt.ask 不保留平台工作流、输入输出和任务身份，不能作为等价替换。 |
| 408 | 总结文本<br>`chatgpt.summary` | `xbot_visual.chatgpt.completions` | `result = xbot.chatgpt.ask(question, timeout=timeout)`<br>`result = engine.chatgpt_completions(provider, model, question, **options)` | 7 / 1 | **SDK分支**。简单问答可用 ask；原 provider/model/knowledge/images/prompt 等配置要完整保留时使用 ShadowBot 实例方法；摘要/提取/翻译/分析/润色需保留原模板、长度与输出约定。<br>签名：[1](#api-82) [2](#api-18) |
| 409 | 从文本中提炼内容<br>`chatgpt.extract` | `xbot_visual.chatgpt.completions` | `result = xbot.chatgpt.ask(question, timeout=timeout)`<br>`result = engine.chatgpt_completions(provider, model, question, **options)` | 7 / 1 | **SDK分支**。简单问答可用 ask；原 provider/model/knowledge/images/prompt 等配置要完整保留时使用 ShadowBot 实例方法；摘要/提取/翻译/分析/润色需保留原模板、长度与输出约定。<br>签名：[1](#api-82) [2](#api-18) |
| 410 | 翻译文本<br>`chatgpt.translate` | `xbot_visual.chatgpt.completions` | `result = xbot.chatgpt.ask(question, timeout=timeout)`<br>`result = engine.chatgpt_completions(provider, model, question, **options)` | 7 / 1 | **SDK分支**。简单问答可用 ask；原 provider/model/knowledge/images/prompt 等配置要完整保留时使用 ShadowBot 实例方法；摘要/提取/翻译/分析/润色需保留原模板、长度与输出约定。<br>签名：[1](#api-82) [2](#api-18) |
| 411 | 分析文本<br>`chatgpt.analyze` | `xbot_visual.chatgpt.completions` | `result = xbot.chatgpt.ask(question, timeout=timeout)`<br>`result = engine.chatgpt_completions(provider, model, question, **options)` | 7 / 1 | **SDK分支**。简单问答可用 ask；原 provider/model/knowledge/images/prompt 等配置要完整保留时使用 ShadowBot 实例方法；摘要/提取/翻译/分析/润色需保留原模板、长度与输出约定。<br>签名：[1](#api-82) [2](#api-18) |
| 412 | 润色文本<br>`chatgpt.polishing` | `xbot_visual.chatgpt.completions` | `result = xbot.chatgpt.ask(question, timeout=timeout)`<br>`result = engine.chatgpt_completions(provider, model, question, **options)` | 7 / 1 | **SDK分支**。简单问答可用 ask；原 provider/model/knowledge/images/prompt 等配置要完整保留时使用 ShadowBot 实例方法；摘要/提取/翻译/分析/润色需保留原模板、长度与输出约定。<br>签名：[1](#api-82) [2](#api-18) |

<a id="group-42"></a>

### 42. 工作队列（4 项）

| # | 指令 title / name | 原 function | xbot / Python 写法 | In / Out | 方式与差异 |
| ---: | --- | --- | --- | ---: | --- |
| 413 | 新增队列项<br>`workqueue.enqueue` | `xbot_visual.workqueue.enqueue` | —；未确认公开等价接口 | 5 / 0 | **待补接口**。未核对到公开 xbot 工作队列方法；需正式平台 API 或保留原指令。队列锁定、循环领取、状态、重入队和平台标识不能用本地 queue.Queue 代替。 |
| 414 | 循环获取队列项<br>`workqueue.loop_queue` | `xbot_visual.workqueue.loop_queue` | —；未确认公开等价接口 | 1 / 1 | **待补接口**。未核对到公开 xbot 工作队列方法；需正式平台 API 或保留原指令。队列锁定、循环领取、状态、重入队和平台标识不能用本地 queue.Queue 代替。 |
| 415 | 更新队列项<br>`workqueue.update_item` | `xbot_visual.workqueue.update_item` | —；未确认公开等价接口 | 3 / 0 | **待补接口**。未核对到公开 xbot 工作队列方法；需正式平台 API 或保留原指令。队列锁定、循环领取、状态、重入队和平台标识不能用本地 queue.Queue 代替。 |
| 416 | 队列项重新排队<br>`workqueue.reenqueue` | `xbot_visual.workqueue.reenqueue` | —；未确认公开等价接口 | 4 / 0 | **待补接口**。未核对到公开 xbot 工作队列方法；需正式平台 API 或保留原指令。队列锁定、循环领取、状态、重入队和平台标识不能用本地 queue.Queue 代替。 |

## 未确认公开等价接口的条目

这些条目已纳入上面 416 项对应清单；此处集中列出，方便后续补充官方能力。

| name | 原 function | 原因 |
| --- | --- | --- |
| `programing.onDelayRunSwitch` | `xbot_visual.programing.on_delay_run_switch` | 未确认公开的批量等待开关。可在指定作用域内为每个相关动作安排 xbot.sleep(delay)，但这属于组合改造；整个区块前/后只 sleep 一次不等价。 |
| `programing.offDelayRunSwitch` | `xbot_visual.programing.off_delay_run_switch` | 未确认公开的批量等待开关。可在指定作用域内为每个相关动作安排 xbot.sleep(delay)，但这属于组合改造；整个区块前/后只 sleep 一次不等价。 |
| `programing.undefined` | `xbot_visual.programing.undefined` | 这是失效/未找到指令占位；先修复依赖并确定实际能力，不能静默 pass。 |
| `dir.selected_dirs_or_files` | `xbot_visual.dir.selected_dirs_or_files` | 获取的是资源管理器当前选中文件/目录；未核对到公开 xbot 接口。Windows Shell/COM 可作另行实现，文件选择对话框不等价。 |
| `programing.databook.active` | `xbot_visual.programing.databook.active` | 当前公开 xbot.databook/app.databook 中未核对到激活/创建运行时 Sheet 的等价能力；Excel 的 Sheet API 操作的是不同对象。 |
| `programing.databook.create_sheet` | `xbot_visual.programing.databook.create_sheet` | 当前公开 xbot.databook/app.databook 中未核对到激活/创建运行时 Sheet 的等价能力；Excel 的 Sheet API 操作的是不同对象。 |
| `ai.power` | `xbot_visual.chatgpt.ai_power` | 未核对到 AI Power/AI 工作流调用的公开 xbot 等价方法；普通 xbot.chatgpt.ask 不保留平台工作流、输入输出和任务身份，不能作为等价替换。 |
| `ai.workflow.intergration` | `xbot_visual.ai_power.run_flow` | 未核对到 AI Power/AI 工作流调用的公开 xbot 等价方法；普通 xbot.chatgpt.ask 不保留平台工作流、输入输出和任务身份，不能作为等价替换。 |
| `workqueue.enqueue` | `xbot_visual.workqueue.enqueue` | 未核对到公开 xbot 工作队列方法；需正式平台 API 或保留原指令。队列锁定、循环领取、状态、重入队和平台标识不能用本地 queue.Queue 代替。 |
| `workqueue.loop_queue` | `xbot_visual.workqueue.loop_queue` | 未核对到公开 xbot 工作队列方法；需正式平台 API 或保留原指令。队列锁定、循环领取、状态、重入队和平台标识不能用本地 queue.Queue 代替。 |
| `workqueue.update_item` | `xbot_visual.workqueue.update_item` | 未核对到公开 xbot 工作队列方法；需正式平台 API 或保留原指令。队列锁定、循环领取、状态、重入队和平台标识不能用本地 queue.Queue 代替。 |
| `workqueue.reenqueue` | `xbot_visual.workqueue.reenqueue` | 未核对到公开 xbot 工作队列方法；需正式平台 API 或保留原指令。队列锁定、循环领取、状态、重入队和平台标识不能用本地 queue.Queue 代替。 |
| `word.paste` | `xbot_visual.word.paste` | 公开 BaseSelection/文档 API 中未找到 paste。前台聚焦并发送粘贴快捷键可作依赖焦点的组合方案，但不能保证 Word/WPS 的后台粘贴、格式和选区语义；不虚构 selection.paste()。 |

## 来源与可复核数据

以下为资料生成时的来源记录；`backups/...` 是原项目的归档路径，不随 Skill 安装，也不是调用这些接口的前提。SDK 本机路径用于标明取证版本，不作为迁移目标的固定路径；需要重新核对时查询目标客户端公开 API。

- 公共目录页面：`https://www.yingdao.com/community/rpa-flow/rpa-flow`
- 目录版本：`xybot-front-rpa-flow/online/120`；入口符号：`$Ve`。
- 原始 JS 资源（仅作为数据解析）：`https://winrobot-pub-a-cos.yingdao.com/static/xybot-front-rpa-flow/online/120/assets/index-CEho0400.js`
- 资源 SHA-256：`dcac314af570bfd075f636dcfbdf94b8458c7fac1a85c59c7b81949cdb9c1899`。
- 当前 SDK 根目录：`D:\Program Files\ShadowBot\shadowbot-6.4.14\Resources\Code-Activity\Zh-CN`。
- 完整原始目录：`backups/20261201-xbot-function-mapping/catalog.full.json`；42 组及逐项顺序：`backups/20261201-xbot-function-mapping/catalog.groups.json`；机器可读对应表：`backups/20261201-xbot-function-mapping/mapping.reviewed.json`。
- SDK 扫描结果：`backups/20261201-xbot-function-mapping/sdk.inventory.json`；新接口只读核对结果：`backups/20261201-xbot-function-mapping/api.verified-updates.json`；OCR 接口核对结果：`backups/20261201-xbot-function-mapping/api.ocr-domains.json`。
- 便捷入口依据客户端 `Resources/Skills/xbot-sdk.zip` 内文档及 `xbot/__init__.py` 公开别名；剪贴板、对话框、数据表格、OCR、ChatGPT 的归档分别为 `backups/20261201-xbot-function-mapping/runtime-docs/references/standard/` 下的 `clipboard.md`、`dialog.md`、`databook.md`、`ocr.md`、`chatgpt.md`。
- 资源接口依据应用自动生成的 `package.resources` 与 SDK `xbot/primitives.py` 中 `ResourceReader`；需应用包上下文。
- SDK 源码存根和 API 索引有时不完全一致。例：`get_active` 的 mode 在源码有默认值、索引要求显式传入，示例统一显式传入；`auto_handle_popup` 的 package 参数差异已在该行标明。

## 附录：清单所用公开接口签名

下列类限定名称用于定位声明；业务代码请按上文使用真实对象实例。源码路径相对于当前 SDK 根目录；`backups/...` 路径相对于本文所在项目根目录。这里只读核对接口，没有导入/执行 SDK 存根。

<a id="api-1"></a>

### `package.resources.copy_to`

```python
copy_to(self, filename, dest_filename)
```

证据：`xbot/primitives.py`，第 44 行；ResourceReader 公开签名。

<a id="api-2"></a>

### `package.resources.copy_to_clipboard`

```python
copy_to_clipboard(self, filenames)
```

证据：`xbot/primitives.py`，第 53 行；ResourceReader 公开签名。

<a id="api-3"></a>

### `package.resources.get_bytes`

```python
get_bytes(self, filename) -> bytes
```

证据：`xbot/primitives.py`，第 35 行；ResourceReader 公开签名。

<a id="api-4"></a>

### `package.resources.get_path`

```python
get_path(self, filename) -> str
```

证据：`xbot/primitives.py`，第 32 行；ResourceReader 公开签名。

<a id="api-5"></a>

### `package.resources.get_text`

```python
get_text(self, filename, encoding='utf-8') -> str
```

证据：`xbot/primitives.py`，第 22 行；ResourceReader 公开签名。

<a id="api-6"></a>

### `xbot.ado.Database`

```python
__init__(self, *, engine_kind = 'ODBC') -> None
```

证据：`xbot/ado.py`，第 15 行；源码签名。

<a id="api-7"></a>

### `xbot.ado.Database.close`

```python
close(self)
```

证据：`xbot/ado.py`，第 42 行；源码签名。

<a id="api-8"></a>

### `xbot.ado.Database.exec`

```python
exec(self, sql, timeout_seconds=20, result_toString = True) -> typing.List[typing.List[str]]
```

证据：`xbot/ado.py`，第 25 行；源码签名。

<a id="api-9"></a>

### `xbot.ado.Database.exec_many`

```python
exec_many(self, sql, data)
```

证据：`xbot/ado.py`，第 39 行；源码签名。

<a id="api-10"></a>

### `xbot.ado.Database.open`

```python
open(self, conn_str)
```

证据：`xbot/ado.py`，第 18 行；源码签名。

<a id="api-11"></a>

### `xbot.ai.AliyunAI`

```python
__init__(self, app_code = None)
```

证据：`xbot/ai/aliyun.py`，第 15 行；源码签名。

<a id="api-12"></a>

### `xbot.ai.BaiduAI`

```python
__init__(self, api_key = None, secret_key = None)
```

证据：`xbot/ai/baidu.py`，第 15 行；源码签名。

<a id="api-13"></a>

### `xbot.ai.BaiduAI.lexical_analysis`

```python
lexical_analysis(self, text, flag)
```

证据：`xbot/ai/baidu.py`，第 148 行；源码签名。

<a id="api-14"></a>

### `xbot.ai.BaiduAI.lexical_analysis_include_location`

```python
lexical_analysis_include_location(self, text, flag)
```

证据：`xbot/ai/baidu.py`，第 159 行；源码签名。

<a id="api-15"></a>

### `xbot.ai.BaiduAI.sentiment_analysis`

```python
sentiment_analysis(self, text)
```

证据：`xbot/ai/baidu.py`，第 170 行；源码签名。

<a id="api-16"></a>

### `xbot.ai.BaiduAI.text_similarity`

```python
text_similarity(self, src_text, target_text)
```

证据：`xbot/ai/baidu.py`，第 178 行；源码签名。

<a id="api-17"></a>

### `xbot.ai.ShadowBot`

```python
__init__(self)
```

证据：`xbot/ai/shadowbot.py`，第 22 行；源码签名。

<a id="api-18"></a>

### `xbot.ai.ShadowBot.chatgpt_completions`

```python
chatgpt_completions(self, provider, model, question, max_words='', temperature=1, knowledge=[], prompt="", images=None, common_info = None, timeout = 180)
```

证据：`xbot/ai/shadowbot.py`，第 184 行；源码签名。

<a id="api-19"></a>

### `xbot.ai.ShadowBot.lexical_analysis`

```python
lexical_analysis(self, text, flag)
```

证据：`xbot/ai/shadowbot.py`，第 145 行；源码签名。

<a id="api-20"></a>

### `xbot.ai.ShadowBot.lexical_analysis_include_location`

```python
lexical_analysis_include_location(self, text, flag)
```

证据：`xbot/ai/shadowbot.py`，第 155 行；源码签名。

<a id="api-21"></a>

### `xbot.ai.ShadowBot.sentiment_analysis`

```python
sentiment_analysis(self, text)
```

证据：`xbot/ai/shadowbot.py`，第 167 行；源码签名。

<a id="api-22"></a>

### `xbot.ai.ShadowBot.text_similarity`

```python
text_similarity(self, src_text, target_texts)
```

证据：`xbot/ai/shadowbot.py`，第 176 行；源码签名。

<a id="api-23"></a>

### `xbot.ai.TencentAI`

```python
__init__(self, secret_id = None, secret_key = None, token = '')
```

证据：`xbot/ai/tencent.py`，第 14 行；源码签名。

<a id="api-24"></a>

### `xbot.ai.TencentAI.lexical_analysis`

```python
lexical_analysis(self, text, flag)
```

证据：`xbot/ai/tencent.py`，第 142 行；源码签名。

<a id="api-25"></a>

### `xbot.ai.TencentAI.lexical_analysis_include_location`

```python
lexical_analysis_include_location(self, text, flag)
```

证据：`xbot/ai/tencent.py`，第 153 行；源码签名。

<a id="api-26"></a>

### `xbot.ai.TencentAI.sentiment_analysis`

```python
sentiment_analysis(self, text)
```

证据：`xbot/ai/tencent.py`，第 164 行；源码签名。

<a id="api-27"></a>

### `xbot.ai.TencentAI.text_similarity`

```python
text_similarity(self, src_text, target_text)
```

证据：`xbot/ai/tencent.py`，第 172 行；源码签名。

<a id="api-28"></a>

### `xbot.ai.aibase.AIBase.click_text_in_screen`

```python
click_text_in_screen(self, target_text, button='left', click_type='click', keys='none', delay_after=1, move_mouse=True, anchor=None, occurrence=1, edition = None) -> None
```

证据：`xbot/ai/aibase.py`，第 103 行；源码签名。

<a id="api-29"></a>

### `xbot.ai.aibase.AIBase.click_text_in_window`

```python
click_text_in_window(self, hwnd, target_text, button='left', click_type='click', keys='none', delay_after=1, move_mouse=True, anchor=None, occurrence=1, edition = None) -> None
```

证据：`xbot/ai/aibase.py`，第 144 行；源码签名。

<a id="api-30"></a>

### `xbot.ai.aibase.AIBase.hover_on_text_in_screen`

```python
hover_on_text_in_screen(self, target_text, delay_after=1, anchor=None, occurrence=1, edition = None) -> None
```

证据：`xbot/ai/aibase.py`，第 54 行；源码签名。

<a id="api-31"></a>

### `xbot.ai.aibase.AIBase.hover_on_text_in_window`

```python
hover_on_text_in_window(self, hwnd, target_text, delay_after=1, anchor=None, occurrence=1, edition = None) -> None
```

证据：`xbot/ai/aibase.py`，第 78 行；源码签名。

<a id="api-32"></a>

### `xbot.ai.aibase.AIBase.ocr_from_clipboard_image`

```python
ocr_from_clipboard_image(self, edition = None) -> typing.List[str]
```

证据：`xbot/ai/aibase.py`，第 46 行；源码签名。

<a id="api-33"></a>

### `xbot.ai.aibase.AIBase.ocr_from_file`

```python
ocr_from_file(self, image_path, edition = None) -> typing.List[str]
```

证据：`xbot/ai/aibase.py`，第 11 行；源码签名。

<a id="api-34"></a>

### `xbot.ai.aibase.AIBase.ocr_from_screen`

```python
ocr_from_screen(self, region=None, edition = None) -> typing.List[str]
```

证据：`xbot/ai/aibase.py`，第 33 行；源码签名。

<a id="api-35"></a>

### `xbot.ai.aibase.AIBase.ocr_from_window`

```python
ocr_from_window(self, hwnd, region=None, edition = None) -> typing.List[str]
```

证据：`xbot/ai/aibase.py`，第 19 行；源码签名。

<a id="api-36"></a>

### `xbot.ai.aliyun.AliyunAI.advanced`

```python
advanced(self, xbot_image, prob = False, char_info = False, rotate = False, table = False, sort_page = False)
```

证据：`xbot/ai/aliyun.py`，第 37 行；源码签名。

<a id="api-37"></a>

### `xbot.ai.aliyun.AliyunAI.bank_card`

```python
bank_card(self, xbot_image)
```

证据：`xbot/ai/aliyun.py`，第 81 行；源码签名。

<a id="api-38"></a>

### `xbot.ai.aliyun.AliyunAI.general`

```python
general(self, xbot_image, min_size = 16, output_prob = True, output_keypoints = False, skip_detection = False, without_predicting_direction = False)
```

证据：`xbot/ai/aliyun.py`，第 22 行；源码签名。

<a id="api-39"></a>

### `xbot.ai.aliyun.AliyunAI.id_card`

```python
id_card(self, xbot_image, side = 'face')
```

证据：`xbot/ai/aliyun.py`，第 61 行；源码签名。

<a id="api-40"></a>

### `xbot.ai.aliyun.AliyunAI.license_plate`

```python
license_plate(self, xbot_image, multi_crop = False)
```

证据：`xbot/ai/aliyun.py`，第 71 行；源码签名。

<a id="api-41"></a>

### `xbot.ai.aliyun.AliyunAI.table`

```python
table(self, xbot_image, dir_assure = False, line_less = False, save_to_excel = False, excel_path = '')
```

证据：`xbot/ai/aliyun.py`，第 105 行；源码签名。

<a id="api-42"></a>

### `xbot.ai.aliyun.AliyunAI.taxi_invoice`

```python
taxi_invoice(self, xbot_image)
```

证据：`xbot/ai/aliyun.py`，第 97 行；源码签名。

<a id="api-43"></a>

### `xbot.ai.aliyun.AliyunAI.train_ticket`

```python
train_ticket(self, xbot_image)
```

证据：`xbot/ai/aliyun.py`，第 89 行；源码签名。

<a id="api-44"></a>

### `xbot.ai.aliyun.AliyunAI.vat_invoice`

```python
vat_invoice(self, xbot_image)
```

证据：`xbot/ai/aliyun.py`，第 52 行；源码签名。

<a id="api-45"></a>

### `xbot.ai.baidu.BaiduAI.bank_card`

```python
bank_card(self, xbot_image, detect_direction = True)
```

证据：`xbot/ai/baidu.py`，第 112 行；源码签名。

<a id="api-46"></a>

### `xbot.ai.baidu.BaiduAI.general`

```python
general(self, xbot_image, recognize_granularity = "big", detect_direction = False, detect_language = False, paragraph = False, vertexes_location = False, probability = False)
```

证据：`xbot/ai/baidu.py`，第 49 行；源码签名。

<a id="api-47"></a>

### `xbot.ai.baidu.BaiduAI.general_basic`

```python
general_basic(self, xbot_image, detect_direction = False, detect_language = False, paragraph = False, probability = False)
```

证据：`xbot/ai/baidu.py`，第 23 行；源码签名。

<a id="api-48"></a>

### `xbot.ai.baidu.BaiduAI.id_card`

```python
id_card(self, xbot_image, id_card_side = 'front', detect_risk = False, detect_photo = False)
```

证据：`xbot/ai/baidu.py`，第 90 行；源码签名。

<a id="api-49"></a>

### `xbot.ai.baidu.BaiduAI.license_plate`

```python
license_plate(self, xbot_image, multi_detect = False)
```

证据：`xbot/ai/baidu.py`，第 102 行；源码签名。

<a id="api-50"></a>

### `xbot.ai.baidu.BaiduAI.table`

```python
table(self, xbot_image, save_to_excel = False, excel_path = '')
```

证据：`xbot/ai/baidu.py`，第 138 行；源码签名。

<a id="api-51"></a>

### `xbot.ai.baidu.BaiduAI.taxi_invoice`

```python
taxi_invoice(self, xbot_image)
```

证据：`xbot/ai/baidu.py`，第 130 行；源码签名。

<a id="api-52"></a>

### `xbot.ai.baidu.BaiduAI.train_ticket`

```python
train_ticket(self, xbot_image)
```

证据：`xbot/ai/baidu.py`，第 122 行；源码签名。

<a id="api-53"></a>

### `xbot.ai.baidu.BaiduAI.vat_invoice`

```python
vat_invoice(self, xbot_image, is_pdf = False, pdf_page_number = 1)
```

证据：`xbot/ai/baidu.py`，第 79 行；源码签名。

<a id="api-54"></a>

### `xbot.ai.shadowbot.ShadowBot.bank_card`

```python
bank_card(self, xbot_image)
```

证据：`xbot/ai/shadowbot.py`，第 109 行；源码签名。

<a id="api-55"></a>

### `xbot.ai.shadowbot.ShadowBot.cloud_captcha`

```python
cloud_captcha(self, channel, model, base64_image) -> str
```

证据：`xbot/ai/shadowbot.py`，第 30 行；源码签名。

<a id="api-56"></a>

### `xbot.ai.shadowbot.ShadowBot.general_basic`

```python
general_basic(self, xbot_image, is_pdf = False, pdf_page_number = 1)
```

证据：`xbot/ai/shadowbot.py`，第 34 行；源码签名。

<a id="api-57"></a>

### `xbot.ai.shadowbot.ShadowBot.id_card`

```python
id_card(self, xbot_image, card_side = 'FRONT', crop_idcard = False, crop_portrait = False, quality = False, multi_card_detect = False, copy_warn = False, border_check_warn = False, reshoot_warn = False, detect_ps_warn = False, tempid_warn = False, invalid_date_warn = False, reflect_warn = False)
```

证据：`xbot/ai/shadowbot.py`，第 78 行；源码签名。

<a id="api-58"></a>

### `xbot.ai.shadowbot.ShadowBot.license_plate`

```python
license_plate(self, xbot_image)
```

证据：`xbot/ai/shadowbot.py`，第 101 行；源码签名。

<a id="api-59"></a>

### `xbot.ai.shadowbot.ShadowBot.table`

```python
table(self, xbot_image, is_pdf = False, pdf_page_number = 1, save_to_excel = False, excel_path = '')
```

证据：`xbot/ai/shadowbot.py`，第 133 行；源码签名。

<a id="api-60"></a>

### `xbot.ai.shadowbot.ShadowBot.taxi_invoice`

```python
taxi_invoice(self, xbot_image)
```

证据：`xbot/ai/shadowbot.py`，第 125 行；源码签名。

<a id="api-61"></a>

### `xbot.ai.shadowbot.ShadowBot.train_ticket`

```python
train_ticket(self, xbot_image)
```

证据：`xbot/ai/shadowbot.py`，第 117 行；源码签名。

<a id="api-62"></a>

### `xbot.ai.shadowbot.ShadowBot.ttshitucaptcha`

```python
ttshitucaptcha(self, thirdPartyCode, typeid, base64_image, *, typename = '', remark = '', base64_imageback = '') -> str
```

证据：`xbot/ai/shadowbot.py`，第 25 行；源码签名。

<a id="api-63"></a>

### `xbot.ai.shadowbot.ShadowBot.vat_invoice`

```python
vat_invoice(self, xbot_image, is_pdf = False, pdf_page_number = 1)
```

证据：`xbot/ai/shadowbot.py`，第 68 行；源码签名。

<a id="api-64"></a>

### `xbot.ai.tencent.TencentAI.bank_card`

```python
bank_card(self, xbot_image)
```

证据：`xbot/ai/tencent.py`，第 106 行；源码签名。

<a id="api-65"></a>

### `xbot.ai.tencent.TencentAI.general_basic`

```python
general_basic(self, xbot_image, is_pdf = False, pdf_page_number = 1)
```

证据：`xbot/ai/tencent.py`，第 22 行；源码签名。

<a id="api-66"></a>

### `xbot.ai.tencent.TencentAI.id_card`

```python
id_card(self, xbot_image, card_side = 'FRONT', crop_idcard = False, crop_portrait = False, quality = False, multi_card_detect = False, copy_warn = False, border_check_warn = False, reshoot_warn = False, detect_ps_warn = False, tempid_warn = False, invalid_date_warn = False, reflect_warn = False)
```

证据：`xbot/ai/tencent.py`，第 70 行；源码签名。

<a id="api-67"></a>

### `xbot.ai.tencent.TencentAI.license_plate`

```python
license_plate(self, xbot_image)
```

证据：`xbot/ai/tencent.py`，第 97 行；源码签名。

<a id="api-68"></a>

### `xbot.ai.tencent.TencentAI.table`

```python
table(self, xbot_image, is_pdf = False, pdf_page_number = 1, save_to_excel = False, excel_path = '')
```

证据：`xbot/ai/tencent.py`，第 132 行；源码签名。

<a id="api-69"></a>

### `xbot.ai.tencent.TencentAI.taxi_invoice`

```python
taxi_invoice(self, xbot_image)
```

证据：`xbot/ai/tencent.py`，第 123 行；源码签名。

<a id="api-70"></a>

### `xbot.ai.tencent.TencentAI.train_ticket`

```python
train_ticket(self, xbot_image)
```

证据：`xbot/ai/tencent.py`，第 115 行；源码签名。

<a id="api-71"></a>

### `xbot.ai.tencent.TencentAI.vat_invoice`

```python
vat_invoice(self, xbot_image, is_pdf = False, pdf_page_number = 1)
```

证据：`xbot/ai/tencent.py`，第 59 行；源码签名。

<a id="api-72"></a>

### `xbot.app.dialog.show_confirm`

```python
show_confirm(message, title=strings.Dialog_Confirm_Title) -> bool
```

证据：`xbot/app/dialog.py`，第 26 行；源码签名。

<a id="api-73"></a>

### `xbot.app.get_app_params`

```python
get_app_params(param_key)
```

证据：`xbot/app/__init__.py`，第 29 行；源码签名。

<a id="api-74"></a>

### `xbot.app.logging.debug`

```python
debug(text, block=None)
```

证据：`xbot/app/logging.py`，第 19 行；源码签名。

<a id="api-75"></a>

### `xbot.app.logging.error`

```python
error(text, block=None)
```

证据：`xbot/app/logging.py`，第 56 行；源码签名。

<a id="api-76"></a>

### `xbot.app.logging.export`

```python
export(save_path)
```

证据：`xbot/app/logging.py`，第 64 行；源码签名。

<a id="api-77"></a>

### `xbot.app.logging.info`

```python
info(text, block=None)
```

证据：`xbot/app/logging.py`，第 28 行；源码签名。

<a id="api-78"></a>

### `xbot.app.logging.warning`

```python
warning(text, block=None)
```

证据：`xbot/app/logging.py`，第 47 行；源码签名。

<a id="api-79"></a>

### `xbot.app.storage.read`

```python
read(key) -> str
```

证据：`xbot/app/storage.py`，第 21 行；源码签名。

<a id="api-80"></a>

### `xbot.app.storage.write`

```python
write(key, content)
```

证据：`xbot/app/storage.py`，第 11 行；源码签名。

<a id="api-81"></a>

### `xbot.asset.get_asset`

```python
get_asset(asset_type, asset_name, encrypt_flag = '0', asset_info = None)
```

证据：`xbot/asset.py`，第 10 行；源码签名。

<a id="api-82"></a>

### `xbot.chatgpt.ask`

```python
ask(question, timeout=180)
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/chatgpt.md`，第 18 行；随客户端公开文档。

<a id="api-83"></a>

### `xbot.clipboard.clear`

```python
clear()
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/clipboard.md`，第 60 行；随客户端公开文档。

<a id="api-84"></a>

### `xbot.clipboard.get_text`

```python
get_text()
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/clipboard.md`，第 40 行；随客户端公开文档。

<a id="api-85"></a>

### `xbot.clipboard.set_file`

```python
set_file(file_paths)
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/clipboard.md`，第 80 行；随客户端公开文档。

<a id="api-86"></a>

### `xbot.clipboard.set_text`

```python
set_text(value)
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/clipboard.md`，第 18 行；随客户端公开文档。

<a id="api-87"></a>

### `xbot.databook.append_column`

```python
append_column(values, begin_row=1)
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/databook.md`，第 254 行；随客户端公开文档。

<a id="api-88"></a>

### `xbot.databook.append_row`

```python
append_row(values, begin_column="A")
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/databook.md`，第 81 行；随客户端公开文档。

<a id="api-89"></a>

### `xbot.databook.clear`

```python
clear()
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/databook.md`，第 329 行；随客户端公开文档。

<a id="api-90"></a>

### `xbot.databook.export_data`

```python
export_data(file_path, export_header=False)
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/databook.md`，第 486 行；随客户端公开文档。

<a id="api-91"></a>

### `xbot.databook.get_cell`

```python
get_cell(row, column)
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/databook.md`，第 156 行；随客户端公开文档。

<a id="api-92"></a>

### `xbot.databook.get_column`

```python
get_column(column, begin_row=1)
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/databook.md`，第 205 行；随客户端公开文档。

<a id="api-93"></a>

### `xbot.databook.get_column_description`

```python
get_column_description(column)
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/databook.md`，第 514 行；随客户端公开文档。

<a id="api-94"></a>

### `xbot.databook.get_column_name_by_description`

```python
get_column_name_by_description(description)
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/databook.md`，第 561 行；随客户端公开文档。

<a id="api-95"></a>

### `xbot.databook.get_range`

```python
get_range(begin_row, begin_column, end_row, end_column)
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/databook.md`，第 397 行；随客户端公开文档。

<a id="api-96"></a>

### `xbot.databook.get_row`

```python
get_row(index)
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/databook.md`，第 33 行；随客户端公开文档。

<a id="api-97"></a>

### `xbot.databook.get_row_count`

```python
get_row_count()
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/databook.md`，第 353 行；随客户端公开文档。

<a id="api-98"></a>

### `xbot.databook.import_data`

```python
import_data(file_path, sheet_name, import_header=False)
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/databook.md`，第 456 行；随客户端公开文档。

<a id="api-99"></a>

### `xbot.databook.insert_column`

```python
insert_column(column, values, begin_row=1)
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/databook.md`，第 279 行；随客户端公开文档。

<a id="api-100"></a>

### `xbot.databook.insert_row`

```python
insert_row(index, values, begin_column="A")
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/databook.md`，第 106 行；随客户端公开文档。

<a id="api-101"></a>

### `xbot.databook.remove_columns`

```python
remove_columns(columns)
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/databook.md`，第 305 行；随客户端公开文档。

<a id="api-102"></a>

### `xbot.databook.remove_rows`

```python
remove_rows(indices)
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/databook.md`，第 132 行；随客户端公开文档。

<a id="api-103"></a>

### `xbot.databook.set_cell`

```python
set_cell(row, column, value)
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/databook.md`，第 179 行；随客户端公开文档。

<a id="api-104"></a>

### `xbot.databook.set_column`

```python
set_column(column, values, begin_row=1)
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/databook.md`，第 228 行；随客户端公开文档。

<a id="api-105"></a>

### `xbot.databook.set_column_description`

```python
set_column_description(column, description)
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/databook.md`，第 536 行；随客户端公开文档。

<a id="api-106"></a>

### `xbot.databook.set_range`

```python
set_range(begin_row, begin_column, values)
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/databook.md`，第 422 行；随客户端公开文档。

<a id="api-107"></a>

### `xbot.databook.set_row`

```python
set_row(index, values, begin_column="A")
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/databook.md`，第 55 行；随客户端公开文档。

<a id="api-108"></a>

### `xbot.dialog.custom`

```python
custom(settings, dialog_title=None, default_btn="确定", is_auto_click=False, timeout=None, globals=None, locals=None, storage_key="block_id")
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/dialog.md`，第 84 行；随客户端公开文档。

<a id="api-109"></a>

### `xbot.dialog.date_time`

```python
date_time(title, label, kind="date", format="yyyy-MM-dd", begin_date=None, end_date=None, storage_key="block_id")
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/dialog.md`，第 179 行；随客户端公开文档。

<a id="api-110"></a>

### `xbot.dialog.input`

```python
input(title, label, type="input", value="", storage_key="block_id")
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/dialog.md`，第 147 行；随客户端公开文档。

<a id="api-111"></a>

### `xbot.dialog.message`

```python
message(title, message, buttons="确定", default_button="", use_wait_timeout=False, wait_seconds=None)
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/dialog.md`，第 48 行；随客户端公开文档。

<a id="api-112"></a>

### `xbot.dialog.notify`

```python
notify(operation_kind="show", level="info", placement="top", message="", timeout=3)
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/dialog.md`，第 327 行；随客户端公开文档。

<a id="api-113"></a>

### `xbot.dialog.select`

```python
select(title, label, select_type="combobox", select_model="single", values="", is_selected_first=True, storage_key="block_id")
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/dialog.md`，第 226 行；随客户端公开文档。

<a id="api-114"></a>

### `xbot.dialog.select_file`

```python
select_file(title, filter="所有文件 (.*)|*.*", is_multi=False, is_checked_exists=False, folder="")
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/dialog.md`，第 266 行；随客户端公开文档。

<a id="api-115"></a>

### `xbot.dialog.select_folder`

```python
select_folder(title, folder="")
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/dialog.md`，第 298 行；随客户端公开文档。

<a id="api-116"></a>

### `xbot.dialog.workbook`

```python
workbook(title, message)
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/dialog.md`，第 122 行；随客户端公开文档。

<a id="api-117"></a>

### `xbot.excel.BaseWorkBook.active_sheet_by_index`

```python
active_sheet_by_index(self, index)
```

证据：`xbot/excel/workbook/baseworkbook.py`，第 43 行；源码签名。

<a id="api-118"></a>

### `xbot.excel.BaseWorkBook.active_sheet_by_name`

```python
active_sheet_by_name(self, name)
```

证据：`xbot/excel/workbook/baseworkbook.py`，第 49 行；源码签名。

<a id="api-119"></a>

### `xbot.excel.BaseWorkBook.close`

```python
close(self)
```

证据：`xbot/excel/workbook/baseworkbook.py`，第 22 行；源码签名。

<a id="api-120"></a>

### `xbot.excel.BaseWorkBook.copy_sheet`

```python
copy_sheet(self, name, new_name,is_cover) -> BaseWorkSheet
```

证据：`xbot/excel/workbook/baseworkbook.py`，第 96 行；源码签名。

<a id="api-121"></a>

### `xbot.excel.BaseWorkBook.copy_sheet_to_workbook`

```python
copy_sheet_to_workbook(self, name, workbook, new_name,is_cover) -> BaseWorkSheet
```

证据：`xbot/excel/workbook/baseworkbook.py`，第 105 行；源码签名。

<a id="api-122"></a>

### `xbot.excel.BaseWorkBook.create_pivot_table`

```python
create_pivot_table(self, setting, source, sheet_name=None, pivot_name=None)
```

证据：`xbot/excel/workbook/baseworkbook.py`，第 134 行；源码签名。

<a id="api-123"></a>

### `xbot.excel.BaseWorkBook.create_sheet`

```python
create_sheet(self, name, create_way) -> BaseWorkSheet
```

证据：`xbot/excel/workbook/baseworkbook.py`，第 33 行；源码签名。

<a id="api-124"></a>

### `xbot.excel.BaseWorkBook.delete_sheet`

```python
delete_sheet(self, name)
```

证据：`xbot/excel/workbook/baseworkbook.py`，第 89 行；源码签名。

<a id="api-125"></a>

### `xbot.excel.BaseWorkBook.execute_macro`

```python
execute_macro(self, macro)
```

证据：`xbot/excel/workbook/baseworkbook.py`，第 75 行；源码签名。

<a id="api-126"></a>

### `xbot.excel.BaseWorkBook.export_to_pdf`

```python
export_to_pdf(self, pdf_name, sheet_name=None, all_sheets=False, override=True)
```

证据：`xbot/excel/workbook/baseworkbook.py`，第 161 行；源码签名。

<a id="api-127"></a>

### `xbot.excel.BaseWorkBook.filter_pivot_table`

```python
filter_pivot_table(self, sheet_name, name_or_index, field_name, select_type, filter_value_list)
```

证据：`xbot/excel/workbook/baseworkbook.py`，第 150 行；源码签名。

<a id="api-128"></a>

### `xbot.excel.BaseWorkBook.get_all_sheets`

```python
get_all_sheets(self) -> typing.List[BaseWorkSheet]
```

证据：`xbot/excel/workbook/baseworkbook.py`，第 82 行；源码签名。

<a id="api-129"></a>

### `xbot.excel.BaseWorkBook.get_selected_range`

```python
get_selected_range(self) -> typing.Tuple
```

证据：`xbot/excel/workbook/baseworkbook.py`，第 115 行；源码签名。

<a id="api-130"></a>

### `xbot.excel.BaseWorkBook.refresh_data`

```python
refresh_data(self)
```

证据：`xbot/excel/workbook/baseworkbook.py`，第 129 行；源码签名。

<a id="api-131"></a>

### `xbot.excel.BaseWorkBook.refresh_pivot_table`

```python
refresh_pivot_table(self, name_or_index, sheet_name=None, refresh_all=False)
```

证据：`xbot/excel/workbook/baseworkbook.py`，第 142 行；源码签名。

<a id="api-132"></a>

### `xbot.excel.BaseWorkBook.rename_sheet`

```python
rename_sheet(self, name, new_name)
```

证据：`xbot/excel/workbook/baseworkbook.py`，第 121 行；源码签名。

<a id="api-133"></a>

### `xbot.excel.BaseWorkBook.save`

```python
save(self)
```

证据：`xbot/excel/workbook/baseworkbook.py`，第 10 行；源码签名。

<a id="api-134"></a>

### `xbot.excel.BaseWorkBook.save_as`

```python
save_as(self, filename)
```

证据：`xbot/excel/workbook/baseworkbook.py`，第 15 行；源码签名。

<a id="api-135"></a>

### `xbot.excel.BaseWorkRange.add_validation`

```python
add_validation(self, setting)
```

证据：`xbot/excel/workrange/baseworkrange.py`，第 79 行；源码签名。

<a id="api-136"></a>

### `xbot.excel.BaseWorkRange.clear_format`

```python
clear_format(self)
```

证据：`xbot/excel/workrange/baseworkrange.py`，第 57 行；源码签名。

<a id="api-137"></a>

### `xbot.excel.BaseWorkRange.set_column_width`

```python
set_column_width(self, mode, value=None)
```

证据：`xbot/excel/workrange/baseworkrange.py`，第 63 行；源码签名。

<a id="api-138"></a>

### `xbot.excel.BaseWorkRange.set_format`

```python
set_format(self, setting)
```

证据：`xbot/excel/workrange/baseworkrange.py`，第 7 行；源码签名。

<a id="api-139"></a>

### `xbot.excel.BaseWorkRange.set_row_height`

```python
set_row_height(self, mode, value=None)
```

证据：`xbot/excel/workrange/baseworkrange.py`，第 71 行；源码签名。

<a id="api-140"></a>

### `xbot.excel.BaseWorkSheet.append_column`

```python
append_column(self, values, begin_row_index = 1)
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 158 行；源码签名。

<a id="api-141"></a>

### `xbot.excel.BaseWorkSheet.append_row`

```python
append_row(self, values, begin_column_name = 'A')
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 88 行；源码签名。

<a id="api-142"></a>

### `xbot.excel.BaseWorkSheet.clear`

```python
clear(self)
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 109 行；源码签名。

<a id="api-143"></a>

### `xbot.excel.BaseWorkSheet.clear_range`

```python
clear_range(self, begin_row_num, begin_column_name, end_row_num, end_column_name, target='all')
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 218 行；源码签名。

<a id="api-144"></a>

### `xbot.excel.BaseWorkSheet.clear_used_range`

```python
clear_used_range(self,  target='all')
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 235 行；源码签名。

<a id="api-145"></a>

### `xbot.excel.BaseWorkSheet.copy_range`

```python
copy_range(self, begin_row_num, begin_column_name, end_row_num, end_column_name)
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 241 行；源码签名。

<a id="api-146"></a>

### `xbot.excel.BaseWorkSheet.copy_used_range`

```python
copy_used_range(self)
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 264 行；源码签名。

<a id="api-147"></a>

### `xbot.excel.BaseWorkSheet.custom_sort`

```python
custom_sort(self, range, sort_setting)
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 358 行；源码签名。

<a id="api-148"></a>

### `xbot.excel.BaseWorkSheet.get_cell`

```python
get_cell(self, row_num, col_name, *, using_text=False) -> any
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 10 行；源码签名。

<a id="api-149"></a>

### `xbot.excel.BaseWorkSheet.get_column`

```python
get_column(self, col_name, *, using_text=False) -> typing.List[any]
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 28 行；源码签名。

<a id="api-150"></a>

### `xbot.excel.BaseWorkSheet.get_first_free_column`

```python
get_first_free_column(self) -> str
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 175 行；源码签名。

<a id="api-151"></a>

### `xbot.excel.BaseWorkSheet.get_first_free_column_on_row`

```python
get_first_free_column_on_row(self, row_num) -> str
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 211 行；源码签名。

<a id="api-152"></a>

### `xbot.excel.BaseWorkSheet.get_first_free_row`

```python
get_first_free_row(self) -> int
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 190 行；源码签名。

<a id="api-153"></a>

### `xbot.excel.BaseWorkSheet.get_first_free_row_on_column`

```python
get_first_free_row_on_column(self, column_name) -> int
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 204 行；源码签名。

<a id="api-154"></a>

### `xbot.excel.BaseWorkSheet.get_last_column`

```python
get_last_column(self) -> str
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 182 行；源码签名。

<a id="api-155"></a>

### `xbot.excel.BaseWorkSheet.get_name`

```python
get_name(self) -> str
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 151 行；源码签名。

<a id="api-156"></a>

### `xbot.excel.BaseWorkSheet.get_range`

```python
get_range(self, begin_row_num, begin_column_name, end_row_num, end_column_name, *, using_text=False, using_text_cols=[]) -> typing.List[typing.List[any]]
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 37 行；源码签名。

<a id="api-157"></a>

### `xbot.excel.BaseWorkSheet.get_row`

```python
get_row(self, row_num, *, using_text=False, using_text_cols=[]) -> typing.List[any]
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 19 行；源码签名。

<a id="api-158"></a>

### `xbot.excel.BaseWorkSheet.get_row_count`

```python
get_row_count(self) -> int
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 114 行；源码签名。

<a id="api-159"></a>

### `xbot.excel.BaseWorkSheet.get_used_range`

```python
get_used_range(self, *, using_text=False, using_text_cols=[]) -> typing.List[typing.List[any]]
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 49 行；源码签名。

<a id="api-160"></a>

### `xbot.excel.BaseWorkSheet.insert_blank_column`

```python
insert_blank_column(self, column_name, amount=1)
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 305 行；源码签名。

<a id="api-161"></a>

### `xbot.excel.BaseWorkSheet.insert_blank_row`

```python
insert_blank_row(self, row_num, amount=1)
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 298 行；源码签名。

<a id="api-162"></a>

### `xbot.excel.BaseWorkSheet.insert_column`

```python
insert_column(self, column_name, values, begin_row_index = 1)
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 166 行；源码签名。

<a id="api-163"></a>

### `xbot.excel.BaseWorkSheet.insert_row`

```python
insert_row(self, row_num, values, begin_column_name = 'A')
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 95 行；源码签名。

<a id="api-164"></a>

### `xbot.excel.BaseWorkSheet.paste_range`

```python
paste_range(self, row_num, column_name, copy_formula=True)
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 269 行；源码签名。

<a id="api-165"></a>

### `xbot.excel.BaseWorkSheet.paste_range_ex`

```python
paste_range_ex(self, row_num, column_name, paste_type = -4104, paste_special_operation = -4142, skip_blanks = False, transpose = False)
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 278 行；源码签名。

<a id="api-166"></a>

### `xbot.excel.BaseWorkSheet.remove_column`

```python
remove_column(self, column_name)
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 197 行；源码签名。

<a id="api-167"></a>

### `xbot.excel.BaseWorkSheet.remove_duplicate_row`

```python
remove_duplicate_row(self, column_name, contain_header = False, start_row = 1)
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 290 行；源码签名。

<a id="api-168"></a>

### `xbot.excel.BaseWorkSheet.remove_row`

```python
remove_row(self, row_num)
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 103 行；源码签名。

<a id="api-169"></a>

### `xbot.excel.BaseWorkSheet.select_range`

```python
select_range(self, begin_row_num, begin_column_name, end_row_num, end_column_name)
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 127 行；源码签名。

<a id="api-170"></a>

### `xbot.excel.BaseWorkSheet.set_column`

```python
set_column(self, col_name, values, begin_row_num = 1)
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 72 行；源码签名。

<a id="api-171"></a>

### `xbot.excel.BaseWorkSheet.set_column_hidden`

```python
set_column_hidden(self, column_name, hidden = False)
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 352 行；源码签名。

<a id="api-172"></a>

### `xbot.excel.BaseWorkSheet.set_range`

```python
set_range(self, row_num, col_name, values)
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 80 行；源码签名。

<a id="api-173"></a>

### `xbot.excel.BaseWorkSheet.set_row`

```python
set_row(self, row_num, values, begin_column_name='A')
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 64 行；源码签名。

<a id="api-174"></a>

### `xbot.excel.BaseWorkSheet.set_row_hidden`

```python
set_row_hidden(self, row_num, hidden = False)
```

证据：`xbot/excel/worksheet/baseworksheet.py`，第 346 行；源码签名。

<a id="api-175"></a>

### `xbot.excel.create`

```python
create(*, kind="office", visible=True, original_file="") -> BaseWorkBook
```

证据：`xbot/excel/__init__.py`，第 27 行；源码签名。

<a id="api-176"></a>

### `xbot.excel.get_active_workbook`

```python
get_active_workbook() -> BaseWorkBook
```

证据：`xbot/excel/__init__.py`，第 60 行；源码签名。

<a id="api-177"></a>

### `xbot.excel.kill_excel_process`

```python
kill_excel_process(close_process, kill_task)
```

证据：`xbot/excel/__init__.py`，第 69 行；源码签名。

<a id="api-178"></a>

### `xbot.excel.open`

```python
open(file_name, *, kind="office", visible=True, password="", write_password="", ignore_formula=False, update_links=False) -> BaseWorkBook
```

证据：`xbot/excel/__init__.py`，第 42 行；源码签名。

<a id="api-179"></a>

### `xbot.ftp.FTPBase.change_workspace_path`

```python
change_workspace_path(self, new_remote_path)
```

证据：`code.activities.xml`；function。

<a id="api-180"></a>

### `xbot.ftp.FTPBase.create_directory`

```python
create_directory(self, new_remote_path)
```

证据：`code.activities.xml`；function。

<a id="api-181"></a>

### `xbot.ftp.FTPBase.delete_file`

```python
delete_file(self, remote_file)
```

证据：`code.activities.xml`；function。

<a id="api-182"></a>

### `xbot.ftp.FTPBase.delete_folder`

```python
delete_folder(self, remote_path)
```

证据：`code.activities.xml`；function。

<a id="api-183"></a>

### `xbot.ftp.FTPBase.download_files`

```python
download_files(self, local_path, download_files, *, download_mode='overwrite')
```

证据：`code.activities.xml`；function。

<a id="api-184"></a>

### `xbot.ftp.FTPBase.download_folders`

```python
download_folders(self, local_path, remote_paths, *, download_mode='overwrite')
```

证据：`code.activities.xml`；function。

<a id="api-185"></a>

### `xbot.ftp.FTPBase.get_ftp_files`

```python
get_ftp_files(self, remote_path='')
```

证据：`code.activities.xml`；function。

<a id="api-186"></a>

### `xbot.ftp.FTPBase.rename_file`

```python
rename_file(self, remote_file, new_name)
```

证据：`code.activities.xml`；function。

<a id="api-187"></a>

### `xbot.ftp.FTPBase.unlogin`

```python
unlogin(self)
```

证据：`code.activities.xml`；function。

<a id="api-188"></a>

### `xbot.ftp.FTPBase.upload_files`

```python
upload_files(self, local_files, *, remote_path='', upload_mode='overwrite')
```

证据：`code.activities.xml`；function。

<a id="api-189"></a>

### `xbot.ftp.FTPBase.upload_folders`

```python
upload_folders(self, local_folders, *, remote_path='', upload_mode='overwrite')
```

证据：`code.activities.xml`；function。

<a id="api-190"></a>

### `xbot.ftp.connect`

```python
connect(server_ip, user_name, *, server_port=21, ispasv=False, server_kind='FTP', login_kind='usePassword', password=None, private_key=None, timeout = 10, is_active=False) -> FTPBase
```

证据：`xbot/ftp/__init__.py`，第 9 行；源码签名。

<a id="api-191"></a>

### `xbot.mobile.MobileElement.click`

```python
click(self, *, delay_after=1, anchor_type='center') -> None
```

证据：`code.activities.xml`；function。

<a id="api-192"></a>

### `xbot.mobile.MobileElement.dblclick`

```python
dblclick(self, *, delay_after=1, anchor_type='center') -> None
```

证据：`code.activities.xml`；function。

<a id="api-193"></a>

### `xbot.mobile.MobileElement.get_attribute`

```python
get_attribute(self, name: str) -> str
```

证据：`code.activities.xml`；function。

<a id="api-194"></a>

### `xbot.mobile.MobileElement.get_bounding`

```python
get_bounding(self) -> tuple
```

证据：`code.activities.xml`；function。

<a id="api-195"></a>

### `xbot.mobile.MobileElement.get_text`

```python
get_text(self) -> str
```

证据：`code.activities.xml`；function。

<a id="api-196"></a>

### `xbot.mobile.MobileElement.input`

```python
input(self, text: str, *, append=False, end_with_enter=False, delay_after=1) -> None
```

证据：`code.activities.xml`；function。

<a id="api-197"></a>

### `xbot.mobile.MobileElement.longpress`

```python
longpress(self, *, delay_after=1, anchor_type='center') -> None
```

证据：`code.activities.xml`；function。

<a id="api-198"></a>

### `xbot.mobile.MobileElement.screenshot`

```python
screenshot(self, folder_path, *, filename=None) -> None
```

证据：`code.activities.xml`；function。

<a id="api-199"></a>

### `xbot.mobile.MobileSession.back`

```python
back(self, delay_after=1) -> None
```

证据：`code.activities.xml`；function。

<a id="api-200"></a>

### `xbot.mobile.MobileSession.click`

```python
click(self, point_x, point_y, *, delay_after=1) -> None
```

证据：`code.activities.xml`；function。

<a id="api-201"></a>

### `xbot.mobile.MobileSession.close`

```python
close(self) -> None
```

证据：`code.activities.xml`；function。

<a id="api-202"></a>

### `xbot.mobile.MobileSession.contains_element`

```python
contains_element(self, selector) -> bool
```

证据：`code.activities.xml`；function。

<a id="api-203"></a>

### `xbot.mobile.MobileSession.enter`

```python
enter(self, delay_after=1) -> None
```

证据：`code.activities.xml`；function。

<a id="api-204"></a>

### `xbot.mobile.MobileSession.find`

```python
find(self, selector, timeout=5) -> xbot.mobile.appium.element.MobileElement
```

证据：`code.activities.xml`；function。

<a id="api-205"></a>

### `xbot.mobile.MobileSession.find_all`

```python
find_all(self, selector, timeout=5) -> List[xbot.mobile.appium.element.MobileElement]
```

证据：`code.activities.xml`；function。

<a id="api-206"></a>

### `xbot.mobile.MobileSession.find_all_by_accessibility_id`

```python
find_all_by_accessibility_id(self, accessibility_id, timeout=5) -> List[xbot.mobile.appium.element.MobileElement]
```

证据：`code.activities.xml`；function。

<a id="api-207"></a>

### `xbot.mobile.MobileSession.find_all_by_id`

```python
find_all_by_id(self, id, timeout=5) -> List[xbot.mobile.appium.element.MobileElement]
```

证据：`code.activities.xml`；function。

<a id="api-208"></a>

### `xbot.mobile.MobileSession.find_all_by_label_name`

```python
find_all_by_label_name(self, label_name, timeout=5) -> List[xbot.mobile.appium.element.MobileElement]
```

证据：`code.activities.xml`；function。

<a id="api-209"></a>

### `xbot.mobile.MobileSession.find_all_by_uiautomator_selector`

```python
find_all_by_uiautomator_selector(self, uiautomator_selector, timeout=5) -> List[xbot.mobile.appium.element.MobileElement]
```

证据：`code.activities.xml`；function。

<a id="api-210"></a>

### `xbot.mobile.MobileSession.find_all_by_xpath`

```python
find_all_by_xpath(self, xpath, timeout=5) -> List[xbot.mobile.appium.element.MobileElement]
```

证据：`code.activities.xml`；function。

<a id="api-211"></a>

### `xbot.mobile.MobileSession.find_by_accessibility_id`

```python
find_by_accessibility_id(self, accessibility_id, timeout=5) -> xbot.mobile.appium.element.MobileElement
```

证据：`code.activities.xml`；function。

<a id="api-212"></a>

### `xbot.mobile.MobileSession.find_by_id`

```python
find_by_id(self, id, timeout=5) -> xbot.mobile.appium.element.MobileElement
```

证据：`code.activities.xml`；function。

<a id="api-213"></a>

### `xbot.mobile.MobileSession.find_by_label_name`

```python
find_by_label_name(self, label_name, timeout=5) -> xbot.mobile.appium.element.MobileElement
```

证据：`code.activities.xml`；function。

<a id="api-214"></a>

### `xbot.mobile.MobileSession.find_by_uiautomator_selector`

```python
find_by_uiautomator_selector(self, uiautomator_selector, timeout=5) -> xbot.mobile.appium.element.MobileElement
```

证据：`code.activities.xml`；function。

<a id="api-215"></a>

### `xbot.mobile.MobileSession.find_by_xpath`

```python
find_by_xpath(self, xpath, timeout=5) -> xbot.mobile.appium.element.MobileElement
```

证据：`code.activities.xml`；function。

<a id="api-216"></a>

### `xbot.mobile.MobileSession.get_clipboard_text`

```python
get_clipboard_text(self) -> str
```

证据：`code.activities.xml`；function。

<a id="api-217"></a>

### `xbot.mobile.MobileSession.get_page_source`

```python
get_page_source(self) -> str
```

证据：`code.activities.xml`；function。

<a id="api-218"></a>

### `xbot.mobile.MobileSession.get_session_detail`

```python
get_session_detail(self) -> dict
```

证据：`code.activities.xml`；function。

<a id="api-219"></a>

### `xbot.mobile.MobileSession.getoriention`

```python
getoriention(self) -> int
```

证据：`code.activities.xml`；function。

<a id="api-220"></a>

### `xbot.mobile.MobileSession.home`

```python
home(self, delay_after=1) -> None
```

证据：`code.activities.xml`；function。

<a id="api-221"></a>

### `xbot.mobile.MobileSession.pull_file`

```python
pull_file(self, path_on_device, file_path) -> None
```

证据：`code.activities.xml`；function。

<a id="api-222"></a>

### `xbot.mobile.MobileSession.push_file`

```python
push_file(self, file_path, path_on_device) -> None
```

证据：`code.activities.xml`；function。

<a id="api-223"></a>

### `xbot.mobile.MobileSession.screenshot`

```python
screenshot(self, folder_path, *, filename=None) -> None
```

证据：`code.activities.xml`；function。

<a id="api-224"></a>

### `xbot.mobile.MobileSession.set_clipboard_text`

```python
set_clipboard_text(self, value) -> None
```

证据：`code.activities.xml`；function。

<a id="api-225"></a>

### `xbot.mobile.MobileSession.setoriention`

```python
setoriention(self, screenOrientation: int) -> None
```

证据：`code.activities.xml`；function。

<a id="api-226"></a>

### `xbot.mobile.MobileSession.swipe`

```python
swipe(self, start_point_x, start_point_y, end_point_x, end_point_y, *, swipe_time=800, delay_after=1) -> None
```

证据：`code.activities.xml`；function。

<a id="api-227"></a>

### `xbot.mobile.MobileSession.switchapp`

```python
switchapp(self, delay_after=1) -> None
```

证据：`code.activities.xml`；function。

<a id="api-228"></a>

### `xbot.mobile.appium.connect_multi`

```python
connect_multi(ingore_failed_device, devices)
```

证据：`xbot/mobile/appium/__init__.py`，第 66 行；源码签名。

<a id="api-229"></a>

### `xbot.mobile.appium.session.MobileSession.close_app`

```python
close_app(self, package_name) -> None
```

证据：`xbot/mobile/appium/session.py`，第 377 行；源码签名。

<a id="api-230"></a>

### `xbot.mobile.appium.session.MobileSession.exist_images`

```python
exist_images(self, image_selectors,  exist_mode, is_find_all_images) -> bool
```

证据：`xbot/mobile/appium/session.py`，第 210 行；源码签名。

<a id="api-231"></a>

### `xbot.mobile.appium.session.MobileSession.find_by_text`

```python
find_by_text(self, text, timeout=5) -> MobileElement
```

证据：`xbot/mobile/appium/session.py`，第 85 行；源码签名。

<a id="api-232"></a>

### `xbot.mobile.appium.session.MobileSession.find_images`

```python
find_images(self, image_selectors,  sudoku_part,offset_x, offset_y) -> array
```

证据：`xbot/mobile/appium/session.py`，第 207 行；源码签名。

<a id="api-233"></a>

### `xbot.mobile.appium.session.MobileSession.find_with_timeout`

```python
find_with_timeout(self, selector, state='appear', timeout=5) -> bool
```

证据：`xbot/mobile/appium/session.py`，第 46 行；源码签名。

<a id="api-234"></a>

### `xbot.mobile.appium.session.MobileSession.lock_screen`

```python
lock_screen(self) -> None
```

证据：`xbot/mobile/appium/session.py`，第 308 行；源码签名。

<a id="api-235"></a>

### `xbot.mobile.appium.session.MobileSession.open_app`

```python
open_app(self, package_name) -> None
```

证据：`xbot/mobile/appium/session.py`，第 371 行；源码签名。

<a id="api-236"></a>

### `xbot.mobile.appium.session.MobileSession.sys_input`

```python
sys_input(self, text, append, end_with_enter,*, delay_after = 1)
```

证据：`xbot/mobile/appium/session.py`，第 338 行；源码签名。

<a id="api-237"></a>

### `xbot.mobile.appium.session.MobileSession.unlock_screen`

```python
unlock_screen(self) -> None
```

证据：`xbot/mobile/appium/session.py`，第 313 行；源码签名。

<a id="api-238"></a>

### `xbot.mobile.appium.session.MobileSession.wait_appear`

```python
wait_appear(self, image_selectors, *, wait_all=False, timeout=5) -> bool
```

证据：`xbot/mobile/appium/session.py`，第 212 行；源码签名。

<a id="api-239"></a>

### `xbot.mobile.appium.session.MobileSession.wait_disappear`

```python
wait_disappear(self, image_selectors, *, wait_all=False, timeout=5) -> bool
```

证据：`xbot/mobile/appium/session.py`，第 217 行；源码签名。

<a id="api-240"></a>

### `xbot.mobile.connect`

```python
connect(appium_url, platform_name, platform_version, device_name, *, additional_capabilities = None)
```

证据：`xbot/mobile/__init__.py`，第 35 行；源码签名。

<a id="api-241"></a>

### `xbot.mobile.connect_by_custom_name`

```python
connect_by_custom_name(custom_name, additionalArgs = None)
```

证据：`xbot/mobile/__init__.py`，第 25 行；源码签名。

<a id="api-242"></a>

### `xbot.ocr.bank_card`

```python
bank_card(image_source: Literal['clipboard', 'disk', 'url', 'window', 'screen', 'foreground_window']='disk', path: str='', url: str='', window: 'xbot.win32.window.Win32Window'=None, image_region: Literal['all_region', 'sub_region']='all_region', region: Any=None)
```

证据：`backups/20261201-xbot-function-mapping/api.ocr-domains.json`，第 1 行；客户端 API 索引。

<a id="api-243"></a>

### `xbot.ocr.general_text`

```python
general_text(image_source="disk", path="", url="", window=None, image_region="all_region", region=None)
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/ocr.md`，第 26 行；随客户端公开文档。

<a id="api-244"></a>

### `xbot.ocr.general_text_with_location`

```python
general_text_with_location(image_source: Literal['clipboard', 'disk', 'url', 'window', 'screen', 'foreground_window']='disk', path: str='', url: str='', window: 'xbot.win32.window.Win32Window'=None, image_region: Literal['all_region', 'sub_region']='all_region', region: Any=None)
```

证据：`backups/20261201-xbot-function-mapping/api.ocr-domains.json`，第 1 行；客户端 API 索引。

<a id="api-245"></a>

### `xbot.ocr.id_card`

```python
id_card(image_source: Literal['clipboard', 'disk', 'url', 'window', 'screen', 'foreground_window']='disk', path: str='', url: str='', window: 'xbot.win32.window.Win32Window'=None, image_region: Literal['all_region', 'sub_region']='all_region', region: Any=None)
```

证据：`backups/20261201-xbot-function-mapping/api.ocr-domains.json`，第 1 行；客户端 API 索引。

<a id="api-246"></a>

### `xbot.ocr.license_plate`

```python
license_plate(image_source: Literal['clipboard', 'disk', 'url', 'window', 'screen', 'foreground_window']='disk', path: str='', url: str='', window: 'xbot.win32.window.Win32Window'=None, image_region: Literal['all_region', 'sub_region']='all_region', region: Any=None)
```

证据：`backups/20261201-xbot-function-mapping/api.ocr-domains.json`，第 1 行；客户端 API 索引。

<a id="api-247"></a>

### `xbot.ocr.table`

```python
table(image_source="disk", path="", url="", window=None, image_region="all_region", region=None)
```

证据：`backups/20261201-xbot-function-mapping/runtime-docs/references/standard/ocr.md`，第 83 行；随客户端公开文档。

<a id="api-248"></a>

### `xbot.ocr.taxi_invoice`

```python
taxi_invoice(image_source: Literal['clipboard', 'disk', 'url', 'window', 'screen', 'foreground_window']='disk', path: str='', url: str='', window: 'xbot.win32.window.Win32Window'=None, image_region: Literal['all_region', 'sub_region']='all_region', region: Any=None)
```

证据：`backups/20261201-xbot-function-mapping/api.ocr-domains.json`，第 1 行；客户端 API 索引。

<a id="api-249"></a>

### `xbot.ocr.train_ticket`

```python
train_ticket(image_source: Literal['clipboard', 'disk', 'url', 'window', 'screen', 'foreground_window']='disk', path: str='', url: str='', window: 'xbot.win32.window.Win32Window'=None, image_region: Literal['all_region', 'sub_region']='all_region', region: Any=None)
```

证据：`backups/20261201-xbot-function-mapping/api.ocr-domains.json`，第 1 行；客户端 API 索引。

<a id="api-250"></a>

### `xbot.ocr.vat_invoice`

```python
vat_invoice(image_source: Literal['clipboard', 'disk', 'url', 'window', 'screen', 'foreground_window']='disk', path: str='', url: str='', window: 'xbot.win32.window.Win32Window'=None, image_region: Literal['all_region', 'sub_region']='all_region', region: Any=None)
```

证据：`backups/20261201-xbot-function-mapping/api.ocr-domains.json`，第 1 行；客户端 API 索引。

<a id="api-251"></a>

### `xbot.pdf.extract_images`

```python
extract_images(path, from_page, to_page, save_to_dir, *, password = None, name_prefix = 'pdf_image') -> typing.List[str]
```

证据：`xbot/pdf.py`，第 15 行；源码签名。

<a id="api-252"></a>

### `xbot.pdf.extract_pages`

```python
extract_pages(path, from_page, to_page, save_to, *, password = None) -> str
```

证据：`xbot/pdf.py`，第 28 行；源码签名。

<a id="api-253"></a>

### `xbot.pdf.extract_text`

```python
extract_text(path, from_page, to_page, *, password = None) -> str
```

证据：`xbot/pdf.py`，第 4 行；源码签名。

<a id="api-254"></a>

### `xbot.pdf.merge_pdfs`

```python
merge_pdfs(paths, save_to, *, passwords = None) -> str
```

证据：`xbot/pdf.py`，第 39 行；源码签名。

<a id="api-255"></a>

### `xbot.pdf.save_pages_to_images`

```python
save_pages_to_images(path, from_page, to_page, save_to_dir, *, password = None, name_prefix = 'pdf_page_image') -> typing.List[str]
```

证据：`xbot/pdf.py`，第 49 行；源码签名。

<a id="api-256"></a>

### `xbot.request.download`

```python
download(url, save_filename, *, connect_timeout=30, wait_complete_timeout=300)
```

证据：`xbot/request.py`，第 22 行；源码签名。

<a id="api-257"></a>

### `xbot.request.send`

```python
send(method, url, *, headers=None, body=None, connect_timeout=30, save_filename=None)
```

证据：`xbot/request.py`，第 10 行；源码签名。

<a id="api-258"></a>

### `xbot.sleep`

```python
sleep(secs: float)
```

证据：`xbot/__init__.py`，第 61 行；源码签名。

<a id="api-259"></a>

### `xbot.system_utils.get_known_folder_path`

```python
get_known_folder_path(uuidstr)
```

证据：`xbot/system_utils.py`，第 48 行；源码签名。

<a id="api-260"></a>

### `xbot.utility.invoke_module`

```python
invoke_module(module, package, function, params) -> any
```

证据：`xbot/utility.py`，第 152 行；源码签名。

<a id="api-261"></a>

### `xbot.utility.launch_process`

```python
launch_process(exe_path, command_line_arguments, working_directory, wait_kind, timeout_for_wait_mainwindow, timeout_for_waitexit, window_style, start_as_admin) -> dict
```

证据：`xbot/utility.py`，第 28 行；源码签名。

<a id="api-262"></a>

### `xbot.utility.retrieve_mails`

```python
retrieve_mails(address, port, use_ssl, username, authcode, *, only_unread=True, top=30, mark_as_read=True, serviceType="IMAP", attachments_savefolder='', folder_name='', keyword_in_from='', keyword_in_to='', keyword_in_subject='', keyword_in_textBody='') -> list
```

证据：`xbot/utility.py`，第 33 行；源码签名。

<a id="api-263"></a>

### `xbot.web.WebBrowser.close`

```python
close(self, *, ignore_beforeunload=False) -> None
```

证据：`xbot/web/browser.py`，第 197 行；源码签名。

<a id="api-264"></a>

### `xbot.web.WebBrowser.dowload_url`

```python
dowload_url(self, url, file_folder, *, file_name=None, overwrite=True, wait_complete=False, wait_complete_timeout=60,  simulative=False, clipboard_input=True, dialog_timeout=20, force_ime_ENG=False, send_key_delay=50,  focus_timeout=1000) -> str
```

证据：`xbot/web/browser.py`，第 415 行；源码签名。

<a id="api-265"></a>

### `xbot.web.WebBrowser.execute_javascript`

```python
execute_javascript(self, code, argument=None, execution_world='ISOLATED') -> Any
```

证据：`xbot/web/browser.py`，第 205 行；源码签名。

<a id="api-266"></a>

### `xbot.web.WebBrowser.extract_table`

```python
extract_table(self, table_selector, *, exclude_thead=False, timeout=20) -> List[List[str]]
```

证据：`xbot/web/browser.py`，第 402 行；源码签名。

<a id="api-267"></a>

### `xbot.web.WebBrowser.find`

```python
find(self, selector, *, timeout=20) -> WebElement
```

证据：`xbot/web/browser.py`，第 358 行；源码签名。

<a id="api-268"></a>

### `xbot.web.WebBrowser.find_all`

```python
find_all(self, selector, *, timeout=20) -> List[WebElement]
```

证据：`xbot/web/browser.py`，第 327 行；源码签名。

<a id="api-269"></a>

### `xbot.web.WebBrowser.find_all_by_css`

```python
find_all_by_css(self, css_selector, *, timeout=20) -> List[WebElement]
```

证据：`xbot/web/browser.py`，第 338 行；源码签名。

<a id="api-270"></a>

### `xbot.web.WebBrowser.find_all_by_xpath`

```python
find_all_by_xpath(self, xpath_selector, *, timeout=20) -> List[WebElement]
```

证据：`xbot/web/browser.py`，第 348 行；源码签名。

<a id="api-271"></a>

### `xbot.web.WebBrowser.find_by_css`

```python
find_by_css(self, css_selector, *, timeout=20) -> WebElement
```

证据：`xbot/web/browser.py`，第 370 行；源码签名。

<a id="api-272"></a>

### `xbot.web.WebBrowser.find_by_xpath`

```python
find_by_xpath(self, xpath_selector, *, timeout=20) -> WebElement
```

证据：`xbot/web/browser.py`，第 380 行；源码签名。

<a id="api-273"></a>

### `xbot.web.WebBrowser.get_html`

```python
get_html(self) -> str
```

证据：`xbot/web/browser.py`，第 71 行；源码签名。

<a id="api-274"></a>

### `xbot.web.WebBrowser.get_javascript_dialog_text`

```python
get_javascript_dialog_text(self, *, wait_appear_timeout=20) -> str
```

证据：`xbot/web/browser.py`，第 261 行；源码签名。

<a id="api-275"></a>

### `xbot.web.WebBrowser.get_responses`

```python
get_responses(self, *, url="", use_wildcard=False, resource_type='All') -> list
```

证据：`xbot/web/browser.py`，第 282 行；源码签名。

<a id="api-276"></a>

### `xbot.web.WebBrowser.get_scroll`

```python
get_scroll(self, *, direction='vertical', location='current') -> float
```

证据：`xbot/web/browser.py`，第 237 行；源码签名。

<a id="api-277"></a>

### `xbot.web.WebBrowser.get_text`

```python
get_text(self) -> str
```

证据：`xbot/web/browser.py`，第 63 行；源码签名。

<a id="api-278"></a>

### `xbot.web.WebBrowser.get_title`

```python
get_title(self) -> str
```

证据：`xbot/web/browser.py`，第 55 行；源码签名。

<a id="api-279"></a>

### `xbot.web.WebBrowser.get_url`

```python
get_url(self) -> str
```

证据：`xbot/web/browser.py`，第 47 行；源码签名。

<a id="api-280"></a>

### `xbot.web.WebBrowser.go_back`

```python
go_back(self, *, load_timeout=20, ignore_beforeunload=False) -> None
```

证据：`xbot/web/browser.py`，第 146 行；源码签名。

<a id="api-281"></a>

### `xbot.web.WebBrowser.go_forward`

```python
go_forward(self, *, load_timeout=20, ignore_beforeunload=False) -> None
```

证据：`xbot/web/browser.py`，第 155 行；源码签名。

<a id="api-282"></a>

### `xbot.web.WebBrowser.handle_javascript_dialog`

```python
handle_javascript_dialog(self, dialog_result='ok', *, text=None, wait_appear_timeout=20) -> None
```

证据：`xbot/web/browser.py`，第 249 行；源码签名。

<a id="api-283"></a>

### `xbot.web.WebBrowser.http_request`

```python
http_request(self, url, *, method='GET', headers=None, body=None, save_filename=None, connect_timeout=30, dowload_timeout=5*60)
```

证据：`xbot/web/browser.py`，第 525 行；源码签名。

<a id="api-284"></a>

### `xbot.web.WebBrowser.is_element_displayed`

```python
is_element_displayed(self, selector) -> bool
```

证据：`xbot/web/browser.py`，第 390 行；源码签名。

<a id="api-285"></a>

### `xbot.web.WebBrowser.navigate`

```python
navigate(self, url, *, load_timeout=20, ignore_beforeunload=False) -> None
```

证据：`xbot/web/browser.py`，第 136 行；源码签名。

<a id="api-286"></a>

### `xbot.web.WebBrowser.reload`

```python
reload(self, ignore_cache=False, *, load_timeout=20, ignore_beforeunload=False) -> None
```

证据：`xbot/web/browser.py`，第 164 行；源码签名。

<a id="api-287"></a>

### `xbot.web.WebBrowser.screenshot`

```python
screenshot(self, folder_path, *, file_name=None, full_size=True, piece_height=0, height=0) -> None
```

证据：`xbot/web/browser.py`，第 440 行；源码签名。

<a id="api-288"></a>

### `xbot.web.WebBrowser.scroll_to`

```python
scroll_to(self, *, location='bottom', behavior='smooth', top=0, left=0) -> None
```

证据：`xbot/web/browser.py`，第 220 行；源码签名。

<a id="api-289"></a>

### `xbot.web.WebBrowser.start_monitor_network`

```python
start_monitor_network(self, *, url="", use_wildcard=False, resource_type='All') -> None
```

证据：`xbot/web/browser.py`，第 270 行；源码签名。

<a id="api-290"></a>

### `xbot.web.WebBrowser.stop_load`

```python
stop_load(self) -> None
```

证据：`xbot/web/browser.py`，第 174 行；源码签名。

<a id="api-291"></a>

### `xbot.web.WebBrowser.stop_monitor_network`

```python
stop_monitor_network(self) -> None
```

证据：`xbot/web/browser.py`，第 295 行；源码签名。

<a id="api-292"></a>

### `xbot.web.WebBrowser.wait_appear`

```python
wait_appear(self, selector_or_element, timeout=20) -> bool
```

证据：`xbot/web/browser.py`，第 301 行；源码签名。

<a id="api-293"></a>

### `xbot.web.WebBrowser.wait_disappear`

```python
wait_disappear(self, selector_or_element, timeout=20) -> bool
```

证据：`xbot/web/browser.py`，第 314 行；源码签名。

<a id="api-294"></a>

### `xbot.web.WebBrowser.wait_load_completed`

```python
wait_load_completed(self, timeout=20) -> None
```

证据：`xbot/web/browser.py`，第 189 行；源码签名。

<a id="api-295"></a>

### `xbot.web.WebElement.check`

```python
check(self, mode='check', delay_after=1) -> None
```

证据：`xbot/web/element.py`，第 316 行；源码签名。

<a id="api-296"></a>

### `xbot.web.WebElement.child_at`

```python
child_at(self, index) -> WebElement
```

证据：`xbot/web/element.py`，第 109 行；源码签名。

<a id="api-297"></a>

### `xbot.web.WebElement.children`

```python
children(self) -> list[WebElement]
```

证据：`xbot/web/element.py`，第 101 行；源码签名。

<a id="api-298"></a>

### `xbot.web.WebElement.click`

```python
click(self, *, button='left', simulative=True, keys='none', delay_after=1, move_mouse=False, anchor=None) -> None
```

证据：`xbot/web/element.py`，第 134 行；源码签名。

<a id="api-299"></a>

### `xbot.web.WebElement.clipboard_input`

```python
clipboard_input(self, text: str, *, append=False, focus_timeout=1000, delay_after=1, send_key_delay=50, click_before_input= True, anchor=None,input_check=False, retry_times=3, check_value="") -> None
```

证据：`xbot/web/element.py`，第 225 行；源码签名。

<a id="api-300"></a>

### `xbot.web.WebElement.dblclick`

```python
dblclick(self, *, simulative=True, delay_after=1, move_mouse=False, anchor=None) -> None
```

证据：`xbot/web/element.py`，第 166 行；源码签名。

<a id="api-301"></a>

### `xbot.web.WebElement.download`

```python
download(self, file_folder, *, file_name=None, overwrite=True, wait_complete=True, wait_complete_timeout=300, simulative=False, clipboard_input=True, dialog_timeout=20, force_ime_ENG=False, send_key_delay=50, focus_timeout=1000) -> str
```

证据：`xbot/web/element.py`，第 675 行；源码签名。

<a id="api-302"></a>

### `xbot.web.WebElement.drag_to`

```python
drag_to(self, *, simulative=True, behavior='smooth', top=0, left=0, delay_after=1, anchor=None, move_speed='middle') -> None
```

证据：`xbot/web/element.py`，第 593 行；源码签名。

<a id="api-303"></a>

### `xbot.web.WebElement.extract_table`

```python
extract_table(self) -> typing.List[typing.Tuple]
```

证据：`xbot/web/element.py`，第 483 行；源码签名。

<a id="api-304"></a>

### `xbot.web.WebElement.get_all_select_items`

```python
get_all_select_items(self) -> typing.List[str]
```

证据：`xbot/web/element.py`，第 382 行；源码签名。

<a id="api-305"></a>

### `xbot.web.WebElement.get_attribute`

```python
get_attribute(self, name: str) -> str
```

证据：`xbot/web/element.py`，第 407 行；源码签名。

<a id="api-306"></a>

### `xbot.web.WebElement.get_bounding`

```python
get_bounding(self, to96dpi=True, relative_to='screen') -> typing.Tuple
```

证据：`xbot/web/element.py`，第 424 行；源码签名。

<a id="api-307"></a>

### `xbot.web.WebElement.get_html`

```python
get_html(self) -> str
```

证据：`xbot/web/element.py`，第 292 行；源码签名。

<a id="api-308"></a>

### `xbot.web.WebElement.get_selected_item`

```python
get_selected_item(self) -> typing.List[str]
```

证据：`xbot/web/element.py`，第 391 行；源码签名。

<a id="api-309"></a>

### `xbot.web.WebElement.get_text`

```python
get_text(self) -> str
```

证据：`xbot/web/element.py`，第 284 行；源码签名。

<a id="api-310"></a>

### `xbot.web.WebElement.get_value`

```python
get_value(self) -> str
```

证据：`xbot/web/element.py`，第 300 行；源码签名。

<a id="api-311"></a>

### `xbot.web.WebElement.hover`

```python
hover(self, simulative=True, delay_after=1, anchor=None) -> None
```

证据：`xbot/web/element.py`，第 261 行；源码签名。

<a id="api-312"></a>

### `xbot.web.WebElement.input`

```python
input(self, text: 'str', *, simulative=True, cdp_input=False, driver_input=False, append=False, contains_hotkey=False, force_ime_ENG=False, send_key_delay=50, focus_timeout=1000, delay_after=1, click_before_input=True, anchor=None, input_check=False, retry_times=3, check_value='') -> 'None'
```

证据：`code.activities.xml`；function。

<a id="api-313"></a>

### `xbot.web.WebElement.next_sibling`

```python
next_sibling(self) -> WebElement
```

证据：`xbot/web/element.py`，第 126 行；源码签名。

<a id="api-314"></a>

### `xbot.web.WebElement.parent`

```python
parent(self) -> WebElement
```

证据：`xbot/web/element.py`，第 93 行；源码签名。

<a id="api-315"></a>

### `xbot.web.WebElement.previous_sibling`

```python
previous_sibling(self) -> WebElement
```

证据：`xbot/web/element.py`，第 118 行；源码签名。

<a id="api-316"></a>

### `xbot.web.WebElement.screenshot`

```python
screenshot(self, folder_path, *, filename=None) -> str
```

证据：`xbot/web/element.py`，第 508 行；源码签名。

<a id="api-317"></a>

### `xbot.web.WebElement.select`

```python
select(self, item: str, *, mode='fuzzy', delay_after=1) -> None
```

证据：`xbot/web/element.py`，第 328 行；源码签名。

<a id="api-318"></a>

### `xbot.web.WebElement.set_attribute`

```python
set_attribute(self, name: str, value: str) -> None
```

证据：`xbot/web/element.py`，第 398 行；源码签名。

<a id="api-319"></a>

### `xbot.web.WebElement.set_value`

```python
set_value(self, value: str) -> None
```

证据：`xbot/web/element.py`，第 308 行；源码签名。

<a id="api-320"></a>

### `xbot.web.WebElement.upload`

```python
upload(self, file_names, *, simulative=False, clipboard_input=True, dialog_timeout=20, force_ime_ENG=False, send_key_delay=50, focus_timeout=1000) -> None
```

证据：`xbot/web/element.py`，第 658 行；源码签名。

<a id="api-321"></a>

### `xbot.web.auto_handle_popup`

```python
auto_handle_popup(handle_method:str, close_button:Selector=None, element_selector:Selector=None, process:str=None, package=None) -> None
```

证据：`xbot/web/__init__.py`，第 299 行；源码签名。

<a id="api-322"></a>

### `xbot.web.close_all`

```python
close_all(mode='cef', *, task_kill=False, ignore_beforeunload=False) -> None
```

证据：`xbot/web/__init__.py`，第 224 行；源码签名。

<a id="api-323"></a>

### `xbot.web.create`

```python
create(url, mode='cef', *, load_timeout=20, stop_if_timeout=False, silent_running=False, executable_path=None, arguments=None) -> WebBrowser
```

证据：`xbot/web/__init__.py`，第 30 行；源码签名。

<a id="api-324"></a>

### `xbot.web.get`

```python
get(title=None, url=None, mode='cef', *, load_timeout=20, use_wildcard=False, stop_if_timeout=False, open_page=False, page_url=None, silent_running=False) -> WebBrowser
```

证据：`xbot/web/__init__.py`，第 55 行；源码签名。

<a id="api-325"></a>

### `xbot.web.get_active`

```python
get_active(mode='cef', *, load_timeout=20, stop_if_timeout=False, silent_running=False) -> WebBrowser
```

证据：`xbot/web/__init__.py`，第 82 行；源码签名。

<a id="api-326"></a>

### `xbot.web.get_all`

```python
get_all(mode='cef', *, title=None, url=None, use_wildcard=False, silent_running=False) -> List[WebBrowser]
```

证据：`xbot/web/__init__.py`，第 101 行；源码签名。

<a id="api-327"></a>

### `xbot.web.get_cookie`

```python
get_cookie(url, mode='cef', *, name=None) -> dict
```

证据：`xbot/web/__init__.py`，第 165 行；源码签名。

<a id="api-328"></a>

### `xbot.web.get_cookies`

```python
get_cookies(url, mode='cef', *, name=None, domain=None, path=None, secure=None, session=None) -> list
```

证据：`xbot/web/__init__.py`，第 121 行；源码签名。

<a id="api-329"></a>

### `xbot.web.get_cookies_v2`

```python
get_cookies_v2(mode='cef', *, name=None, url=None, domain=None, path=None, partition_key=None, secure=None, session=None) -> list
```

证据：`xbot/web/__init__.py`，第 143 行；源码签名。

<a id="api-330"></a>

### `xbot.web.handle_save_dialog`

```python
handle_save_dialog(file_folder, dialog_result='ok', mode='cef', *, file_name=None, overwrite=True, wait_complete=False, wait_complete_timeout=300, simulative=False, clipboard_input=True, wait_appear_timeout=20, force_ime_ENG=False, send_key_delay=50, focus_timeout=1000) -> str
```

证据：`xbot/web/__init__.py`，第 240 行；源码签名。

<a id="api-331"></a>

### `xbot.web.handle_upload_dialog`

```python
handle_upload_dialog(filenames, dialog_result='ok', mode='cef', *, simulative=False, clipboard_input=True, wait_appear_timeout=20, force_ime_ENG=False, send_key_delay=50, focus_timeout=1000) -> None
```

证据：`xbot/web/__init__.py`，第 276 行；源码签名。

<a id="api-332"></a>

### `xbot.web.remove_cookie`

```python
remove_cookie(url, name, mode='cef')
```

证据：`xbot/web/__init__.py`，第 207 行；源码签名。

<a id="api-333"></a>

### `xbot.web.set_cookie`

```python
set_cookie(url, mode='cef', *, name=None, value=None, sessionCookie=True, expires=100, domain=None, path=None, httpOnly=False, secure=False)
```

证据：`xbot/web/__init__.py`，第 183 行；源码签名。

<a id="api-334"></a>

### `xbot.web.set_user_environment`

```python
set_user_environment(mode:str, profile_name=None, specifield_userdata = False, user_data_dir=None) -> None
```

证据：`xbot/web/__init__.py`，第 319 行；源码签名。

<a id="api-335"></a>

### `xbot.win32.Win32Element.check`

```python
check(self, mode='check', delay_after=1) -> None
```

证据：`xbot/win32/element.py`，第 166 行；源码签名。

<a id="api-336"></a>

### `xbot.win32.Win32Element.child_at`

```python
child_at(self, index) -> Win32Element
```

证据：`xbot/win32/element.py`，第 376 行；源码签名。

<a id="api-337"></a>

### `xbot.win32.Win32Element.children`

```python
children(self) -> list[Win32Element]
```

证据：`xbot/win32/element.py`，第 369 行；源码签名。

<a id="api-338"></a>

### `xbot.win32.Win32Element.click`

```python
click(self, button='left', simulative=True, keys='none', delay_after=1, move_mouse=True, anchor=None) -> None
```

证据：`xbot/win32/element.py`，第 29 行；源码签名。

<a id="api-339"></a>

### `xbot.win32.Win32Element.clipboard_input`

```python
clipboard_input(self, text: str, append=False,  focus_timeout=1000, delay_after=1, send_key_delay=50,click_before_input=True, anchor=None) -> None
```

证据：`xbot/win32/element.py`，第 116 行；源码签名。

<a id="api-340"></a>

### `xbot.win32.Win32Element.dblclick`

```python
dblclick(self, simulative=True, delay_after=1, move_mouse=True, anchor=None) -> None
```

证据：`xbot/win32/element.py`，第 62 行；源码签名。

<a id="api-341"></a>

### `xbot.win32.Win32Element.drag_to`

```python
drag_to(self, simulative=True, behavior='smooth', top=0, left=0, delay_after=1, anchor=None, move_speed = 'middle') -> None
```

证据：`xbot/win32/element.py`，第 278 行；源码签名。

<a id="api-342"></a>

### `xbot.win32.Win32Element.get_all_select_items`

```python
get_all_select_items(self) ->typing.List[str]
```

证据：`xbot/win32/element.py`，第 213 行；源码签名。

<a id="api-343"></a>

### `xbot.win32.Win32Element.get_attribute`

```python
get_attribute(self, name: str) -> str
```

证据：`xbot/win32/element.py`，第 237 行；源码签名。

<a id="api-344"></a>

### `xbot.win32.Win32Element.get_bounding`

```python
get_bounding(self, to96dpi=True, relative_to='screen') -> tuple
```

证据：`xbot/win32/element.py`，第 328 行；源码签名。

<a id="api-345"></a>

### `xbot.win32.Win32Element.get_selected_item`

```python
get_selected_item(self) ->typing.List[str]
```

证据：`xbot/win32/element.py`，第 221 行；源码签名。

<a id="api-346"></a>

### `xbot.win32.Win32Element.get_text`

```python
get_text(self) -> str
```

证据：`xbot/win32/element.py`，第 254 行；源码签名。

<a id="api-347"></a>

### `xbot.win32.Win32Element.get_value`

```python
get_value(self) -> str
```

证据：`xbot/win32/element.py`，第 262 行；源码签名。

<a id="api-348"></a>

### `xbot.win32.Win32Element.hover`

```python
hover(self, simulative=True, delay_after=1, anchor=None) -> None
```

证据：`xbot/win32/element.py`，第 143 行；源码签名。

<a id="api-349"></a>

### `xbot.win32.Win32Element.input`

```python
input(self, text: str, simulative=True, append=False, contains_hotkey=False, send_key_delay=50, focus_timeout=1000, delay_after=1, click_before_input=True, anchor=None, force_ime_ENG=False) -> None
```

证据：`xbot/win32/element.py`，第 86 行；源码签名。

<a id="api-350"></a>

### `xbot.win32.Win32Element.next_sibling`

```python
next_sibling(self) -> Win32Element
```

证据：`xbot/win32/element.py`，第 393 行；源码签名。

<a id="api-351"></a>

### `xbot.win32.Win32Element.parent`

```python
parent(self) -> Win32Element
```

证据：`xbot/win32/element.py`，第 362 行；源码签名。

<a id="api-352"></a>

### `xbot.win32.Win32Element.previous_sibling`

```python
previous_sibling(self) -> Win32Element
```

证据：`xbot/win32/element.py`，第 385 行；源码签名。

<a id="api-353"></a>

### `xbot.win32.Win32Element.screenshot`

```python
screenshot(self, folder_path, *, filename=None) -> None
```

证据：`xbot/win32/element.py`，第 312 行；源码签名。

<a id="api-354"></a>

### `xbot.win32.Win32Element.select`

```python
select(self, item: str, mode='fuzzy', delay_after=1) -> None
```

证据：`xbot/win32/element.py`，第 178 行；源码签名。

<a id="api-355"></a>

### `xbot.win32.Win32Element.set_value`

```python
set_value(self, value: str) -> None
```

证据：`xbot/win32/element.py`，第 229 行；源码签名。

<a id="api-356"></a>

### `xbot.win32.Win32Window.activate`

```python
activate(self) -> None
```

证据：`xbot/win32/window.py`，第 40 行；源码签名。

<a id="api-357"></a>

### `xbot.win32.Win32Window.call_transaction`

```python
call_transaction(self, tcode)
```

证据：`xbot/win32/window.py`，第 204 行；源码签名。

<a id="api-358"></a>

### `xbot.win32.Win32Window.close`

```python
close(self) -> None
```

证据：`xbot/win32/window.py`，第 79 行；源码签名。

<a id="api-359"></a>

### `xbot.win32.Win32Window.contains_element`

```python
contains_element(self, selector) -> bool
```

证据：`xbot/win32/window.py`，第 166 行；源码签名。

<a id="api-360"></a>

### `xbot.win32.Win32Window.find`

```python
find(self, selector, *, timeout=20) -> Win32Element
```

证据：`xbot/win32/window.py`，第 128 行；源码签名。

<a id="api-361"></a>

### `xbot.win32.Win32Window.find_all`

```python
find_all(self, selector, *, timeout=20) -> List[Win32Element]
```

证据：`xbot/win32/window.py`，第 115 行；源码签名。

<a id="api-362"></a>

### `xbot.win32.Win32Window.get_detail`

```python
get_detail(self, operation) -> str
```

证据：`xbot/win32/window.py`，第 28 行；源码签名。

<a id="api-363"></a>

### `xbot.win32.Win32Window.move`

```python
move(self, *, x=0, y=0) -> None
```

证据：`xbot/win32/window.py`，第 61 行；源码签名。

<a id="api-364"></a>

### `xbot.win32.Win32Window.read_status_bar`

```python
read_status_bar(self) -> List[str]
```

证据：`xbot/win32/window.py`，第 219 行；源码签名。

<a id="api-365"></a>

### `xbot.win32.Win32Window.resize`

```python
resize(self, *, width=1, height=1) -> None
```

证据：`xbot/win32/window.py`，第 70 行；源码签名。

<a id="api-366"></a>

### `xbot.win32.Win32Window.select_menu_item`

```python
select_menu_item(self, path, timeout: float = -1)
```

证据：`xbot/win32/window.py`，第 228 行；源码签名。

<a id="api-367"></a>

### `xbot.win32.Win32Window.set_state`

```python
set_state(self, flag) -> None
```

证据：`xbot/win32/window.py`，第 47 行；源码签名。

<a id="api-368"></a>

### `xbot.win32.Win32Window.wait_appear`

```python
wait_appear(self, selector_or_element, timeout=20) -> bool
```

证据：`xbot/win32/window.py`，第 140 行；源码签名。

<a id="api-369"></a>

### `xbot.win32.Win32Window.wait_close`

```python
wait_close(self, timeout=20) -> bool
```

证据：`xbot/win32/window.py`，第 102 行；源码签名。

<a id="api-370"></a>

### `xbot.win32.Win32Window.wait_disappear`

```python
wait_disappear(self, selector_or_element, timeout=20) -> bool
```

证据：`xbot/win32/window.py`，第 153 行；源码签名。

<a id="api-371"></a>

### `xbot.win32.Win32Window.wait_focus`

```python
wait_focus(self, timeout=20) -> bool
```

证据：`xbot/win32/window.py`，第 177 行；源码签名。

<a id="api-372"></a>

### `xbot.win32.Win32Window.wait_focusout`

```python
wait_focusout(self, timeout=20) -> bool
```

证据：`xbot/win32/window.py`，第 190 行；源码签名。

<a id="api-373"></a>

### `xbot.win32.Win32Window.wait_load_completed`

```python
wait_load_completed(self, timeout=20) -> bool
```

证据：`xbot/win32/window.py`，第 211 行；源码签名。

<a id="api-374"></a>

### `xbot.win32.element.SAPElement.click_toolbar_button`

```python
click_toolbar_button(self, path, timeout: float = -1)
```

证据：`xbot/win32/element.py`，第 559 行；源码签名。

<a id="api-375"></a>

### `xbot.win32.element.SAPElement.expand_tree_and_select_node`

```python
expand_tree_and_select_node(self, text_path) -> SAPElement
```

证据：`xbot/win32/element.py`，第 437 行；源码签名。

<a id="api-376"></a>

### `xbot.win32.element.SAPElement.get_table_area_text_by_area`

```python
get_table_area_text_by_area(self, start_row_num, end_row_num, start_column_num, end_column_num, need_header=True) -> list[list[str]]
```

证据：`xbot/win32/element.py`，第 496 行；源码签名。

<a id="api-377"></a>

### `xbot.win32.element.SAPElement.get_table_cell_by_rownum_and_columnnum`

```python
get_table_cell_by_rownum_and_columnnum(self, row_num, column_num) -> SAPElement
```

证据：`xbot/win32/element.py`，第 458 行；源码签名。

<a id="api-378"></a>

### `xbot.win32.element.SAPElement.get_table_cell_text_by_rownum_and_columnnum`

```python
get_table_cell_text_by_rownum_and_columnnum(self, row_num, column_num) -> str
```

证据：`xbot/win32/element.py`，第 468 行；源码签名。

<a id="api-379"></a>

### `xbot.win32.element.SAPElement.get_table_column_count`

```python
get_table_column_count(self) -> int
```

证据：`xbot/win32/element.py`，第 451 行；源码签名。

<a id="api-380"></a>

### `xbot.win32.element.SAPElement.get_table_column_text_by_columnnum`

```python
get_table_column_text_by_columnnum(self, column_num) -> list[str]
```

证据：`xbot/win32/element.py`，第 487 行；源码签名。

<a id="api-381"></a>

### `xbot.win32.element.SAPElement.get_table_row_count`

```python
get_table_row_count(self) -> int
```

证据：`xbot/win32/element.py`，第 444 行；源码签名。

<a id="api-382"></a>

### `xbot.win32.element.SAPElement.get_table_row_text_by_rownum`

```python
get_table_row_text_by_rownum(self, row_num) -> list[str]
```

证据：`xbot/win32/element.py`，第 478 行；源码签名。

<a id="api-383"></a>

### `xbot.win32.element.SAPElement.select_date_by_date_range`

```python
select_date_by_date_range(self, start_date: str, end_date: str) -> None
```

证据：`xbot/win32/element.py`，第 505 行；源码签名。

<a id="api-384"></a>

### `xbot.win32.element.SAPElement.select_date_by_week`

```python
select_date_by_week(self, year: int, week: int) -> None
```

证据：`xbot/win32/element.py`，第 514 行；源码签名。

<a id="api-385"></a>

### `xbot.win32.exists`

```python
exists(window) -> bool
```

证据：`xbot/win32/__init__.py`，第 269 行；源码签名。

<a id="api-386"></a>

### `xbot.win32.get`

```python
get(title=None, class_name=None, use_wildcard=False, *, timeout=5) -> Win32Window
```

证据：`xbot/win32/__init__.py`，第 26 行；源码签名。

<a id="api-387"></a>

### `xbot.win32.get_active`

```python
get_active(timeout=5) -> Win32Window
```

证据：`xbot/win32/__init__.py`，第 96 行；源码签名。

<a id="api-388"></a>

### `xbot.win32.get_by_handle`

```python
get_by_handle(handle=None, *, timeout=5) -> Win32Window
```

证据：`xbot/win32/__init__.py`，第 56 行；源码签名。

<a id="api-389"></a>

### `xbot.win32.get_by_selector`

```python
get_by_selector(selector=None, *, timeout=5) -> Win32Window
```

证据：`xbot/win32/__init__.py`，第 70 行；源码签名。

<a id="api-390"></a>

### `xbot.win32.get_ime`

```python
get_ime() -> str
```

证据：`xbot/win32/__init__.py`，第 349 行；源码签名。

<a id="api-391"></a>

### `xbot.win32.get_list`

```python
get_list(title=None, *, use_wildcard=False, timeout=5) -> typing.List[Win32Window]
```

证据：`xbot/win32/__init__.py`，第 41 行；源码签名。

<a id="api-392"></a>

### `xbot.win32.get_mouse_position`

```python
get_mouse_position(relative_to='screen') -> typing.Tuple
```

证据：`xbot/win32/__init__.py`，第 258 行；源码签名。

<a id="api-393"></a>

### `xbot.win32.get_selected_text`

```python
get_selected_text(wait_time = 0, **kwargs) -> str
```

证据：`xbot/win32/__init__.py`，第 279 行；源码签名。

<a id="api-394"></a>

### `xbot.win32.image.click`

```python
click(image_selectors, *, anchor=None, button='left', keys='none', move_mouse=True, timeout=5, delay_after=1) -> None
```

证据：`xbot/win32/image.py`，第 155 行；源码签名。

<a id="api-395"></a>

### `xbot.win32.image.click_on_window`

```python
click_on_window(hWnd, image_selectors, *, anchor=None, button='left', keys='none', move_mouse=True, timeout=5, delay_after=1) -> None
```

证据：`xbot/win32/image.py`，第 195 行；源码签名。

<a id="api-396"></a>

### `xbot.win32.image.dblclick`

```python
dblclick(image_selectors, *, anchor=None, move_mouse=True, timeout=5, delay_after=1) -> None
```

证据：`xbot/win32/image.py`，第 237 行；源码签名。

<a id="api-397"></a>

### `xbot.win32.image.dblclick_on_window`

```python
dblclick_on_window(hWnd, image_selectors, *, anchor=None, move_mouse=True, timeout=5, delay_after=1) -> None
```

证据：`xbot/win32/image.py`，第 267 行；源码签名。

<a id="api-398"></a>

### `xbot.win32.image.hover`

```python
hover(image_selectors, *, anchor=None, timeout=5, delay_after=1) -> None
```

证据：`xbot/win32/image.py`，第 94 行；源码签名。

<a id="api-399"></a>

### `xbot.win32.image.hover_on_window`

```python
hover_on_window(hWnd, image_selectors, *, anchor=None, timeout=5, delay_after=1) -> None
```

证据：`xbot/win32/image.py`，第 124 行；源码签名。

<a id="api-400"></a>

### `xbot.win32.image.wait_appear`

```python
wait_appear(image_selectors, *, wait_all=False, timeout=20) -> bool
```

证据：`xbot/win32/image.py`，第 25 行；源码签名。

<a id="api-401"></a>

### `xbot.win32.image.wait_appear_from_window`

```python
wait_appear_from_window(hWnd, image_selectors, *, wait_all=False, timeout=20) -> bool
```

证据：`xbot/win32/image.py`，第 42 行；源码签名。

<a id="api-402"></a>

### `xbot.win32.image.wait_disappear`

```python
wait_disappear(image_selectors, *, wait_all=False, timeout=20) -> bool
```

证据：`xbot/win32/image.py`，第 59 行；源码签名。

<a id="api-403"></a>

### `xbot.win32.image.wait_disappear_from_window`

```python
wait_disappear_from_window(hWnd, image_selectors, *, wait_all=False, timeout=20) -> bool
```

证据：`xbot/win32/image.py`，第 76 行；源码签名。

<a id="api-404"></a>

### `xbot.win32.lock_screen`

```python
lock_screen()
```

证据：`xbot/win32/__init__.py`，第 306 行；源码签名。

<a id="api-405"></a>

### `xbot.win32.manual_motion_off`

```python
manual_motion_off()
```

证据：`xbot/win32/__init__.py`，第 115 行；源码签名。

<a id="api-406"></a>

### `xbot.win32.manual_motion_on`

```python
manual_motion_on(motion_move=True, motion_click=True, motion_delay=False, min_time=1, max_time=3)
```

证据：`xbot/win32/__init__.py`，第 104 行；源码签名。

<a id="api-407"></a>

### `xbot.win32.minimize_all`

```python
minimize_all()
```

证据：`xbot/win32/__init__.py`，第 121 行；源码签名。

<a id="api-408"></a>

### `xbot.win32.mouse_click`

```python
mouse_click(button='left', click_type='click', hardware_driver_click=False, keys='none', delay_after=1)
```

证据：`xbot/win32/__init__.py`，第 185 行；源码签名。

<a id="api-409"></a>

### `xbot.win32.mouse_click_by_anchor`

```python
mouse_click_by_anchor(rectangle, anchor=None, button='left', click_type='click', keys='none', hardware_driver_click=False, delay_after=1, move_mouse=True)
```

证据：`xbot/win32/__init__.py`，第 209 行；源码签名。

<a id="api-410"></a>

### `xbot.win32.mouse_move`

```python
mouse_move(point_x: int, point_y: int, relative_to='screen', move_speed='instant', delay_after=1)
```

证据：`xbot/win32/__init__.py`，第 129 行；源码签名。

<a id="api-411"></a>

### `xbot.win32.mouse_move_by_anchor`

```python
mouse_move_by_anchor(rectangle, anchor=None, relative_to='screen', move_speed='instant', delay_after=1)
```

证据：`xbot/win32/__init__.py`，第 149 行；源码签名。

<a id="api-412"></a>

### `xbot.win32.mouse_wheel`

```python
mouse_wheel(wheel_direction='down', wheel_times=1, keys='none', delay_after=1)
```

证据：`xbot/win32/__init__.py`，第 239 行；源码签名。

<a id="api-413"></a>

### `xbot.win32.rdp_lock_screen`

```python
rdp_lock_screen(user_name, password)
```

证据：`xbot/win32/__init__.py`，第 312 行；源码签名。

<a id="api-414"></a>

### `xbot.win32.screensaver.append_screen_saver_text`

```python
append_screen_saver_text(text, *, settings = None) -> None
```

证据：`xbot/win32/screensaver.py`，第 53 行；源码签名。

<a id="api-415"></a>

### `xbot.win32.screensaver.clear`

```python
clear() -> None
```

证据：`xbot/win32/screensaver.py`，第 76 行；源码签名。

<a id="api-416"></a>

### `xbot.win32.screensaver.close`

```python
close() -> None
```

证据：`xbot/win32/screensaver.py`，第 84 行；源码签名。

<a id="api-417"></a>

### `xbot.win32.screensaver.open_screen_saver`

```python
open_screen_saver(*, settings = None, default_text = None) -> None
```

证据：`xbot/win32/screensaver.py`，第 8 行；源码签名。

<a id="api-418"></a>

### `xbot.win32.screenshot.save_screen_to_clipboard`

```python
save_screen_to_clipboard(left = 0, top = 0, right = 0, bottom = 0)
```

证据：`xbot/win32/screenshot.py`，第 8 行；源码签名。

<a id="api-419"></a>

### `xbot.win32.screenshot.save_screen_to_file`

```python
save_screen_to_file(image_path, image_format, left = 0, top = 0, right = 0, bottom = 0)
```

证据：`xbot/win32/screenshot.py`，第 15 行；源码签名。

<a id="api-420"></a>

### `xbot.win32.screenshot.save_window_to_file`

```python
save_window_to_file(hwnd, image_path, image_format, left = 0, top = 0, right = 0, bottom = 0)
```

证据：`xbot/win32/screenshot.py`，第 32 行；源码签名。

<a id="api-421"></a>

### `xbot.win32.send_keys`

```python
send_keys(keys='', send_key_delay=50, hardware_driver_input=False, delay_after=1, contains_hotkey = True, force_ime_eng=False)
```

证据：`xbot/win32/__init__.py`，第 171 行；源码签名。

<a id="api-422"></a>

### `xbot.win32.set_ime`

```python
set_ime(lang)
```

证据：`xbot/win32/__init__.py`，第 342 行；源码签名。

<a id="api-423"></a>

### `xbot.win32.unlock_screen`

```python
unlock_screen(user_name, password)
```

证据：`xbot/win32/__init__.py`，第 329 行；源码签名。

<a id="api-424"></a>

### `xbot.word.BaseDocument.close`

```python
close(self) -> None
```

证据：`xbot/word/document/basedocument.py`，第 22 行；源码签名。

<a id="api-425"></a>

### `xbot.word.BaseDocument.export_to_pdf`

```python
export_to_pdf(self, pdf_name, sheet_name=None, all_sheets=False, override=True) -> None
```

证据：`xbot/word/document/basedocument.py`，第 28 行；源码签名。

<a id="api-426"></a>

### `xbot.word.BaseDocument.get_selection`

```python
get_selection(self) -> BaseSelection
```

证据：`xbot/word/document/basedocument.py`，第 38 行；源码签名。

<a id="api-427"></a>

### `xbot.word.BaseDocument.insert_hyperlink`

```python
insert_hyperlink(self, text, hyperlink_url, newline = False) -> None
```

证据：`xbot/word/document/basedocument.py`，第 43 行；源码签名。

<a id="api-428"></a>

### `xbot.word.BaseDocument.insert_table`

```python
insert_table(self, table_data, table_data_format, grid = True, newline = False) -> None
```

证据：`xbot/word/document/basedocument.py`，第 49 行；源码签名。

<a id="api-429"></a>

### `xbot.word.BaseDocument.locate_cursor_to_bookmark`

```python
locate_cursor_to_bookmark(self, bookmark_name, bookmark_cursor_position = 'after_bookmark') -> None
```

证据：`xbot/word/document/basedocument.py`，第 61 行；源码签名。

<a id="api-430"></a>

### `xbot.word.BaseDocument.read_table_from_document`

```python
read_table_from_document(self, find_way, table_index, table_content) -> typing.Any
```

证据：`xbot/word/document/basedocument.py`，第 55 行；源码签名。

<a id="api-431"></a>

### `xbot.word.BaseDocument.save`

```python
save(self) -> None
```

证据：`xbot/word/document/basedocument.py`，第 10 行；源码签名。

<a id="api-432"></a>

### `xbot.word.BaseDocument.save_as`

```python
save_as(self, filename) -> None
```

证据：`xbot/word/document/basedocument.py`，第 15 行；源码签名。

<a id="api-433"></a>

### `xbot.word.create`

```python
create(*, kind='office', visible=True, original_file='') -> BaseDocument
```

证据：`xbot/word/__init__.py`，第 12 行；源码签名。

<a id="api-434"></a>

### `xbot.word.open`

```python
open(file_name, *, kind='office', visible=True, open_password='', edit_password='') -> BaseDocument
```

证据：`xbot/word/__init__.py`，第 25 行；源码签名。

<a id="api-435"></a>

### `xbot.word.selection.baseselection.BaseSelection.copy`

```python
copy(self) -> None
```

证据：`xbot/word/selection/baseselection.py`，第 55 行；源码签名。

<a id="api-436"></a>

### `xbot.word.selection.baseselection.BaseSelection.insert_picture`

```python
insert_picture(self, image_source, image_path, image_scale, newline = False) -> None
```

证据：`xbot/word/selection/baseselection.py`，第 27 行；源码签名。

<a id="api-437"></a>

### `xbot.word.selection.baseselection.BaseSelection.locate_cursor_to_document`

```python
locate_cursor_to_document(self, document_cursor_position = 'end_document') -> None
```

证据：`xbot/word/selection/baseselection.py`，第 44 行；源码签名。

<a id="api-438"></a>

### `xbot.word.selection.baseselection.BaseSelection.locate_cursor_to_text`

```python
locate_cursor_to_text(self, text_content, text_index = 1, text_cursor_position = 'after_text', from_start = True) -> None
```

证据：`xbot/word/selection/baseselection.py`，第 50 行；源码签名。

<a id="api-439"></a>

### `xbot.word.selection.baseselection.BaseSelection.move_cursor`

```python
move_cursor(self, move_direction, move_count, press_shift = False) -> None
```

证据：`xbot/word/selection/baseselection.py`，第 38 行；源码签名。

<a id="api-440"></a>

### `xbot.word.selection.baseselection.BaseSelection.read_text`

```python
read_text(self) -> any
```

证据：`xbot/word/selection/baseselection.py`，第 9 行；源码签名。

<a id="api-441"></a>

### `xbot.word.selection.baseselection.BaseSelection.replace_text`

```python
replace_text(self, search_text, replace_text, replace_all = True, case_sensitive = False) -> int
```

证据：`xbot/word/selection/baseselection.py`，第 32 行；源码签名。

<a id="api-442"></a>

### `xbot.word.selection.baseselection.BaseSelection.write_text`

```python
write_text(self, text, text_format, newline = False) -> None
```

证据：`xbot/word/selection/baseselection.py`，第 16 行；源码签名。

<a id="api-443"></a>

### `xbot.xzip.unzip`

```python
unzip(zip_file_path, unzip_dir_path, *, password=None) -> None
```

证据：`xbot/xzip.py`，第 37 行；源码签名。

<a id="api-444"></a>

### `xbot.xzip.zip`

```python
zip(file_folder_path, zip_file_path, *, compress_level=5, password=None) -> None
```

证据：`xbot/xzip.py`，第 12 行；源码签名。
