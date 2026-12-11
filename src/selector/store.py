"""CLI-owned element CRUD. Preserve XML and refresh an open editor with native reload."""
import argparse
import base64
import hashlib
import json
import os
from pathlib import Path
import re
import struct
import subprocess
import sys
import time
import uuid
from xml.parsers import expat
from xml.etree import ElementTree
from xml.sax.saxutils import quoteattr
import zlib


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def parse_xml(data):
    """Expat byte offsets allow surgical edits without reserializing unknown nodes."""
    parser = expat.ParserCreate()
    nodes, stack = [], []

    def tag_end(start):
        quote = None
        for i in range(start, len(data)):
            c = data[i]
            if quote:
                if c == quote:
                    quote = None
            elif c in (34, 39):
                quote = c
            elif c == 62:
                return i + 1
        raise ValueError("XML 标签不完整")

    def start(name, attrs):
        begin = parser.CurrentByteIndex
        node = dict(tag=name, attrs=attrs, begin=begin, open_end=tag_end(begin),
                    parent=stack[-1] if stack else None, children=[])
        if stack:
            stack[-1]["children"].append(node)
        nodes.append(node)
        stack.append(node)

    def end(name):
        node = stack.pop()
        empty = data[node["begin"]:node["open_end"]].rstrip().endswith(b"/>")
        node["close"] = node["open_end"] if empty else parser.CurrentByteIndex
        node["end"] = node["open_end"] if empty else tag_end(parser.CurrentByteIndex)

    def no_doctype(*_):
        raise ValueError("元素库不允许 DTD/外部实体")

    parser.StartElementHandler, parser.EndElementHandler = start, end
    parser.StartDoctypeDeclHandler = no_doctype
    parser.Parse(data, True)
    require(nodes and nodes[0]["tag"] == "repository", "不是影刀 selectorsV2 元素库")
    return nodes


def png_bytes(value):
    data = base64.b64decode(value, validate=True)
    require(data.startswith(b"\x89PNG\r\n\x1a\n") and len(data) < 64 * 1024 * 1024, "截图必须是完整 PNG")
    pos, dimensions, ended = 8, None, False
    while pos + 12 <= len(data):
        size = struct.unpack(">I", data[pos:pos + 4])[0]
        kind, chunk = data[pos + 4:pos + 8], data[pos + 8:pos + 8 + size]
        require(pos + size + 12 <= len(data), "PNG 数据截断")
        crc = struct.unpack(">I", data[pos + 8 + size:pos + 12 + size])[0]
        require(zlib.crc32(kind + chunk) & 0xffffffff == crc, "PNG 校验失败")
        if kind == b"IHDR":
            dimensions = struct.unpack(">II", chunk[:8])
        if kind == b"IEND":
            ended = True
            break
        pos += size + 12
    require(ended and dimensions and 0 < dimensions[0] * dimensions[1] <= 100_000_000, "PNG 尺寸无效")
    return data, dimensions


OPERATORS = {"equal", "regex", "wildcard", "contains", "notContains", "startsWith",
             "notStartsWith", "endsWith", "notEndsWith", "notEquals", "greaterThan",
             "greaterThanOrEqual", "lessThan", "lessThanOrEqual"}


def locator_xml(bundle):
    require(bundle.get("locator_mode") in ("regular", "xpath"), "未知定位模式")
    path, segments = bundle.get("path"), bundle.get("xpath_segments")
    require(isinstance(path, list) and path and isinstance(segments, list) and segments
            and all(isinstance(s, str) and s.strip() for s in segments), "缺少常规节点或 XPath 分段")
    output = []
    for node in path:
        require(isinstance(node, dict) and isinstance(node.get("name"), str), "常规节点无效")
        require(not node.get("isCustomNamespace"), "暂不支持自定义 XML namespace 元素")
        attributes = node.get("attributes", [])
        require(isinstance(attributes, list), "节点属性无效")
        required, optional, seen = [], [], set()
        for attr in attributes:
            name, operator = attr.get("name", ""), attr.get("operator", "equal")
            require(re.fullmatch(r"[A-Za-z_][\w.\-]*", name) and name != "xmlns" and name not in seen, "节点属性名无效或重复")
            require(operator in OPERATORS and isinstance(attr.get("required"), bool), "节点匹配规则无效")
            require(isinstance(attr.get("value"), (str, int, float, bool)), "节点属性值无效")
            seen.add(name)
            if operator != "equal":
                name = operator + ":" + name
            pair = name + "=" + quoteattr(str(attr["value"]))
            (required if attr["required"] else optional).append(pair)
        selected = ' x:selected="false"' if node.get("selected") is False else ""
        output.append("<web x:name=" + quoteattr(node["name"]) + selected
                      + (" " + " ".join(required) if required else "") + "><optional"
                      + (" " + " ".join(optional) if optional else "") + " /></web>")
    if bundle["locator_mode"] == "xpath":
        output.append('<xpath enable="true">' + "".join("<segment value=" + quoteattr(s) + " />" for s in segments) + "</xpath>")
    return "".join(output).encode("utf-8")


def cli_call(args, *command, payload=None):
    result = subprocess.run([args.cli, *command, "--json"],
                            input=json.dumps(payload, ensure_ascii=False) if payload else None,
                            capture_output=True, encoding="utf-8", timeout=140,
                            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
    response = json.loads(result.stdout or result.stderr)
    require(result.returncode == 0 and response.get("ok") is True,
            "CLI 调用失败: " + str(response.get("error", response)))
    data = response["data"]
    require(data.get("success") is not False, "客户端操作未成功: " + str(data))
    return data


def native(args, command):
    return cli_call(args, "tool", "studio", "call", "xbot-bash", "-", "--expect-app", args.app_id,
                    payload=dict(command=command, explanation="操作元素库并核对编辑器结果"))


def current_user_id(args):
    """The running client's login, never the first cached account or newest file."""
    try:
        result = subprocess.run([args.shell_cli, "auth", "current", "--timeout", "10s"],
                                capture_output=True, encoding="utf-8", timeout=25,
                                creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        response = json.loads(result.stdout or result.stderr)
    except (OSError, subprocess.TimeoutExpired, ValueError) as error:
        raise SelectorError("SELECTOR_ACCOUNT_UNAVAILABLE", "无法读取客户端当前登录账号，停止定位工程目录") from error
    if result.returncode != 0 or not isinstance(response, dict) or response.get("ok") is not True:
        raise SelectorError("SELECTOR_ACCOUNT_UNAVAILABLE", "客户端未能确认当前登录账号，停止定位工程目录")
    account = response.get("data")
    if not isinstance(account, dict) or account.get("loggedIn") is not True:
        raise SelectorError("SELECTOR_ACCOUNT_REQUIRED", "客户端未确认已登录，不能选择本地账号目录")
    user_id = account.get("userId")
    if type(user_id) is int:
        user_id = str(user_id)
    if not isinstance(user_id, str) or not re.fullmatch(r"[0-9]+", user_id):
        raise SelectorError("SELECTOR_ACCOUNT_UNAVAILABLE", "当前账号 userId 无效，不能选择本地账号目录")
    return user_id


def editor_session(args, opened=None, clean=False, check_runtime=True):
    # Full runtime checks guard capture, replacement and reload. Between those
    # boundaries app.current is enough to recheck identity and unsaved edits;
    # spawning the shell for every read used to dominate creation time.
    if check_runtime or opened is not True:
        state = cli_call(args, "state")
        require(type(state.get("hasStudioOpened")) is bool and state.get("hasRunningTask") is False,
                "编辑器状态无法确认或存在运行任务，停止导入")
        actual = state["hasStudioOpened"]
        require(opened is None or actual == opened, "编辑器打开状态发生变化，停止导入")
        if not actual:
            return None
        require(state.get("studioEngineStatus") in ("none", "idle"), "编辑器正在运行，不能 reload")
    app = cli_call(args, "app", "current")["app"]
    require(app.get("app_id") == args.app_id and type(app.get("has_unsaved_changes")) is bool,
            "当前工程已切换或未保存状态无法确认，停止导入")
    if getattr(args, "user_id", None) is not None:
        require(current_user_id(args) == args.user_id, "当前登录账号已切换，停止使用原账号工程目录")
    require(not clean or not app["has_unsaved_changes"], "出现新的未保存编辑，停止以免 reload 丢失修改")
    return app


def verify_open_directory(root, app_id, user_id):
    """A copied package with the same UUID must not be mistaken for the open app."""
    require(isinstance(user_id, str) and re.fullmatch(r"[0-9]+", user_id), "未确认当前登录账号")
    require(isinstance(app_id, str) and re.fullmatch(r"[0-9a-fA-F]{8}(?:-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}", app_id), "当前应用 UUID 无效")
    users = (Path(os.environ["LOCALAPPDATA"]) / "ShadowBot" / "users").resolve()
    account = users / user_id
    expected = account / "apps" / app_id / "xbot_robot"
    require((expected / "package.json").is_file(), "当前登录账号下没有该应用工程；不能使用其他账号的同 UUID 副本")
    require(root.resolve().is_relative_to(account) and root.samefile(expected), "工程目录与当前登录账号或应用不一致，停止导入")
    require(not root.parent.with_name(root.parent.name + "_temp").exists(), "存在只读 View 副本，不能导入")


def xml_signature(data):
    """Ignore native save formatting while checking every attribute and meaningful text."""
    parser = ElementTree.XMLParser(target=ElementTree.TreeBuilder(insert_comments=True, insert_pis=True))
    def walk(node):
        return (node.tag, sorted(node.attrib.items()), node.text if node.text and node.text.strip() else None,
                [(walk(child), child.tail if child.tail and child.tail.strip() else None) for child in node])
    return walk(ElementTree.fromstring(data, parser=parser))


def plan_import(original, bundle, selector_id, image_rel, args):
    locator = locator_xml(bundle)
    similar = bundle["count"] > 1
    semantic = b'<semantic status="disabledSimilarElement" image="" desc="" />' if similar else b""
    nodes = parse_xml(original)
    selectors = [n for n in nodes if n["tag"] == "selector"]
    if args.id:
        matches = [n for n in selectors if n["attrs"].get("id") == args.id]
        require(len(matches) == 1, "元素 ID 不唯一或不存在")
        node = matches[0]
        require(node["attrs"].get("name") == bundle["name"], "更新只允许替换定位及截图，不能修改名称")
        require(node["attrs"].get("version") == "2" and node["attrs"].get("type") == "simple"
                and node["parent"]["attrs"].get("type") == "Web", "只支持 Web/simple/version=2 元素")
        opening = original[node["begin"]:node["open_end"]]
        screenshot = b"screenshot=" + quoteattr(image_rel).encode()
        if "screenshot" in node["attrs"]:
            opening = re.sub(rb'''(?<![\w:.-])screenshot\s*=\s*(?:"[^"]*"|'[^']*')''', lambda _: screenshot, opening, count=1)
        else:
            opening = opening[:-1] + b" " + screenshot + b">"
        edits = [(node["begin"], node["open_end"], opening)]
        children = [n for n in node["children"] if n["tag"] in ("web", "xpath")]
        semantics = [n for n in node["children"] if n["tag"] == "semantic"]
        if similar or any(n["attrs"].get("status") == "disabledSimilarElement" for n in semantics):
            require(len(semantics) <= 1, "元素的 semantic 节点不唯一")
            # Match native captures, including transitions back to a single element.
            marker = semantic or b'<semantic status="disabled" image="" desc="" />'
            if semantics:
                edits.append((semantics[0]["begin"], semantics[0]["end"], marker))
            elif children:
                edits.append((node["close"], node["close"], marker))
            else:
                locator += marker
        if children:
            edits.extend((n["begin"], n["end"], locator if i == 0 else b"") for i, n in enumerate(children))
        else:
            edits.append((node["close"], node["close"], locator))
    else:
        require(not any(n["attrs"].get("name") == bundle["name"] for n in selectors), "同名元素已存在；更新请显式指定 --id")
        groups = [n for n in nodes if n["tag"] == "group" and n["attrs"].get("id") == args.group]
        require(len(groups) == 1 and groups[0]["attrs"].get("type") == "Web", "需要唯一的已有 Web 分组 ID")
        group = groups[0]
        attrs = dict(id=selector_id, name=bundle["name"], type="simple", framework="chrome",
                     processName=group["attrs"].get("processName", "chrome"),
                     winTitle=bundle.get("title", ""), screenshot=image_rel, version="2")
        opening = "<selector " + " ".join(key + "=" + quoteattr(value) for key, value in attrs.items()) + ">"
        xml = opening.encode("utf-8") + locator + semantic + b"</selector>\n"
        group_opening = original[group["begin"]:group["open_end"]]
        if group_opening.rstrip().endswith(b"/>"):
            edits = [(group["begin"], group["end"], group_opening.rstrip()[:-2] + b">" + xml + b"</group>")]
        else:
            edits = [(group["close"], group["close"], xml)]
    modified = original
    # Studio treats namespace declarations on <web> as locator attributes.
    # Declare them on the repository only, as native captures do.
    namespaces = {"x": "rpa://selector/core"}
    for node in bundle["path"]:
        for attr in node["attributes"]:
            operator = attr.get("operator", "equal")
            if operator != "equal":
                namespaces[operator] = "rpa://selector/operator/" + operator
    additions = []
    for prefix, uri in namespaces.items():
        name = "xmlns:" + prefix
        existing = nodes[0]["attrs"].get(name)
        require(existing in (None, uri), "元素库 namespace 冲突")
        if existing is None:
            additions.append(" " + name + "=" + quoteattr(uri))
    if additions:
        position = nodes[0]["open_end"] - 1
        edits.append((position, position, "".join(additions).encode("utf-8")))
    for start, end, content in sorted(edits, reverse=True):
        modified = modified[:start] + content + modified[end:]
    parse_xml(modified)
    return modified


def read_capture(file):
    bundle = json.loads(Path(file).read_text("utf-8-sig"))
    require(bundle.get("schema") == "xbot-web-selector/1" and bundle.get("borders_removed") is True, "需要已完成截图清理的 web selector 采集文件")
    require(isinstance(bundle.get("name"), str) and bundle["name"].strip(), "元素名称不能为空")
    require(type(bundle.get("count")) is int and bundle["count"] > 0, "元素数量无效")
    require(bundle.get("screenshot_scope") == ("element" if bundle["count"] == 1 else "full-page"), "截图范围与元素类型不一致")
    image, dimensions = png_bytes(bundle["screenshot"]["image_base64"])
    locator_xml(bundle)
    return bundle, image, dimensions


BACKUP_LIMIT = 5


def save_backup(args, root, original):
    # Separate applications without storing an extra index or retaining receipts.
    key = digest(os.path.normcase(str(root)).encode("utf-8"))[:24]
    directory = Path(args.backup_root) / key
    directory.mkdir(parents=True, exist_ok=True)
    backup = directory / (str(time.time_ns()) + "-" + uuid.uuid4().hex + ".selectorsV2.backup.xml")
    with backup.open("xb") as f:
        f.write(original)
        f.flush()
        os.fsync(f.fileno())
    return backup


def prune_backups(backup):
    # Only our completed XML backups in this application's directory are eligible.
    files = sorted((p for p in backup.parent.glob("*.selectorsV2.backup.xml")
                    if p.is_file() and not p.is_symlink()),
                   key=lambda p: (p.stat().st_mtime_ns, p.name), reverse=True)
    keep = {backup, *[p for p in files if p != backup][:BACKUP_LIMIT - 1]}
    for path in files:
        if path not in keep:
            path.unlink(missing_ok=True)


def apply_transaction(args, planner, image=None, dimensions=None, image_name=None):
    root, out = Path(args.app_dir).resolve(strict=True), Path(args.out).resolve()
    require(not out.is_relative_to(root), "回执和备份必须在工程外")
    require(json.loads((root / "package.json").read_text("utf-8-sig")).get("uuid") == args.app_id, "app-id 与磁盘工程不一致")
    store = root / "selectorsV2.xml"
    require(store.resolve().is_relative_to(root), "元素库路径超出工程")
    images = root / ".dev" / "screenshot"
    require(images.resolve().is_relative_to(root), "截图目录超出工程")
    original = store.read_bytes()
    # Validate the full input before saving existing edits. Replan after a save.
    modified, details = planner(original)
    direct = getattr(args, "direct", False)
    session = editor_session(args, opened=True if direct else None, check_runtime=not direct)
    opened, saved_existing = session is not None, getattr(args, "saved_existing", False)
    if opened:
        verify_open_directory(root, args.app_id, getattr(args, "user_id", None))
        if session["has_unsaved_changes"]:
            require(not getattr(args, "direct", False), "采集期间出现新的未保存编辑，停止操作，请核对后重试")
            cli_call(args, "app", "save", "--expect-app", args.app_id)
            saved_existing = True
            editor_session(args, opened=True, clean=True, check_runtime=False)
            original = store.read_bytes()
            modified, details = planner(original)
    backup = save_backup(args, root, original)
    # Reserve the report before mutating the project; never overwrite a prior receipt.
    expected_xpath = details.pop("expected_xpath", None)
    report = dict(details, ok=False, applied=False, backup=str(backup),
                  user_id=getattr(args, "user_id", None), project_dir=str(root),
                  before_sha256=digest(original), planned_sha256=digest(modified),
                  editor_opened=opened, saved_existing_changes=saved_existing, reloaded=False,
                  readback_verified=False, persisted_verified=False, phase="prepare")
    def receipt():
        out.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    image_file = images / image_name if image_name else None
    temp = store.with_name("selectorsV2." + str(uuid.uuid4()) + ".tmp")
    applied, image_created, reserved = False, False, False
    try:
        with out.open("x", encoding="utf-8") as f:
            reserved = True
            json.dump(report, f, ensure_ascii=False)
        if image_file:
            report.update(screenshot=str(image_file), image_size=dimensions)
            images.mkdir(parents=True, exist_ok=True)
        if image_file:
            with image_file.open("xb") as f:
                image_created = True
                f.write(image)
        with temp.open("xb") as f:
            f.write(modified)
            f.flush()
            os.fsync(f.fileno())
        editor_session(args, opened=opened, clean=True)
        require(store.read_bytes() == original, "元素库在准备期间发生变化，未写入，请重新回读合并")
        report.update(phase="write", applied=None)
        receipt()
        os.replace(temp, store)
        applied = True
        report.update(applied=True, after_sha256=digest(modified), phase="written")
        receipt()
        if opened:
            editor_session(args, opened=True, clean=True)
            require(store.read_bytes() == modified, "reload 前元素库发生变化，停止刷新；查看回执，不要重复导入")
            report.update(phase="reload", reloaded=None)
            receipt()
            native(args, "xbot-bash app reload")
            report.update(reloaded=True, phase="readback")
            receipt()
            # Native readback asserts --expect-app itself; there is no need
            # for another app.current process between reload and that read.
            name = json.dumps(report["name"], ensure_ascii=False)
            entries = native(args, "xbot-bash selector get --name " + name).get("result", [])
            if report.get("deleted"):
                remaining = any(n["tag"] == "selector" and n["attrs"].get("name") == report["name"] for n in parse_xml(modified))
                require(any(e.get("success") is True for e in entries) == remaining,
                        "reload 后删除结果回读不一致，停止后续保存")
            else:
                require(len(entries) == 1 and entries[0].get("success") is True
                        and entries[0].get("name") == report["name"]
                        and (expected_xpath is None or entries[0].get("xpath") == expected_xpath),
                        "reload 后定位回读不一致，停止后续保存")
            report.update(readback_verified=True, phase="save")
            receipt()
            # Native reload marks the app dirty; save the refreshed repository.
            cli_call(args, "app", "save", "--expect-app", args.app_id)
            editor_session(args, opened=True, clean=True, check_runtime=False)
        actual = store.read_bytes()
        require(xml_signature(actual) == xml_signature(modified) and (image_file is None or image_file.read_bytes() == image),
                "保存后元素库或截图回读不一致；保留备份及已应用状态，不自动回滚")
        report.update(ok=True, phase="complete", after_sha256=digest(actual), persisted_verified=True)
        receipt()
        return report
    except Exception as error:
        report.update(ok=False, applied=applied, error=str(error))
        if reserved:
            receipt()
        raise
    finally:
        temp.unlink(missing_ok=True)
        if image_created and not applied:
            image_file.unlink(missing_ok=True)
        try:
            prune_backups(backup)
        except OSError as error:
            report["backup_cleanup_error"] = str(error)
            if reserved:
                receipt()


class SelectorError(ValueError):
    def __init__(self, code, message):
        super().__init__(message)
        self.code = code


def web_group(node):
    parent = node["parent"]
    while parent:
        if parent["tag"] == "group" and parent["attrs"].get("type") == "Web":
            return parent
        parent = parent["parent"]
    return None


def find_group(nodes, key):
    groups = [n for n in nodes if n["tag"] == "group" and n["attrs"].get("type") == "Web"]
    matches = []
    if key:
        matches = [g for g in groups if g["attrs"].get("id") == key]
        if not matches:
            matches = [g for g in groups if g["attrs"].get("name") == key]
    if len(matches) != 1:
        available = [{"id":g["attrs"].get("id"), "name":g["attrs"].get("name")} for g in groups]
        raise SelectorError("SELECTOR_GROUP_NOT_UNIQUE",
                            "请用 --group 指定唯一的已有 Web 分组名称或 ID：" + json.dumps(available, ensure_ascii=False))
    return matches[0]


def title_group(nodes, bundle):
    title = (bundle.get("title") or "").strip()
    require(title, "网页标题为空，请用 --group 指定已有 Web 分组")
    matches = [n for n in nodes if n["tag"] == "group" and n["attrs"].get("type") == "Web"
               and n["attrs"].get("name") == title]
    # Reuse the first matching Web group in repository order, including duplicate names.
    return (matches[0]["attrs"]["id"], None) if matches else (str(uuid.uuid4()), title)


def find_element(nodes, target, group=None):
    elements = [n for n in nodes if n["tag"] == "selector" and web_group(n)]
    if group:
        group_id = find_group(nodes, group)["attrs"]["id"]
        elements = [n for n in elements if web_group(n)["attrs"].get("id") == group_id]
    matches = [n for n in elements if n["attrs"].get("id") == target]
    if not matches:
        matches = [n for n in elements if n["attrs"].get("name") == target]
    if not matches:
        raise SelectorError("SELECTOR_NOT_FOUND", "未找到元素：" + target)
    if len(matches) != 1:
        raise SelectorError("SELECTOR_AMBIGUOUS", "存在同名元素，请使用准确 ID：" + target)
    return matches[0]


def element_record(original, node, details=False):
    group = web_group(node)
    attrs = node["attrs"]
    record = dict(id=attrs.get("id"), name=attrs.get("name"),
                  group_id=group["attrs"].get("id"), group=group["attrs"].get("name"),
                  locator_mode="xpath" if any(n["tag"] == "xpath" and n["attrs"].get("enable") == "true" for n in node["children"]) else "regular",
                  screenshot=attrs.get("screenshot"))
    if details:
        record["locator_xml"] = original[node["open_end"]:node["close"]].decode("utf-8")
    return record


def edit_attribute(opening, name, value):
    pattern = rb'''(?<![\w:.-])''' + name.encode() + rb'''\s*=\s*(?:"[^"]*"|'[^']*')'''
    replacement = name.encode() + b"=" + quoteattr(value).encode("utf-8")
    if re.search(pattern, opening):
        return re.sub(pattern, lambda _: replacement, opening, count=1)
    end = -2 if opening.rstrip().endswith(b"/>") else -1
    return opening[:end] + b" " + replacement + opening[end:]


def insert_element(original, group, content):
    opening = original[group["begin"]:group["open_end"]]
    if opening.rstrip().endswith(b"/>"):
        return group["begin"], group["end"], opening.rstrip()[:-2] + b">" + content + b"</" + group["tag"].encode() + b">"
    return group["close"], group["close"], content


def plan_direct(original, args, bundle, selector_id, image_rel):
    require(digest(original) == args.store_hash, "元素库在采集或准备期间发生变化，未写入，请重新查询")
    nodes = parse_xml(original)
    if args.operation == "create":
        new_group = getattr(args, "new_group", None)
        if new_group:
            # Insert the group and element in the same guarded replacement. A
            # failed capture/plan must not leave an empty group in the project.
            attrs = dict(id=args.group_id, name=new_group, type="Web", processName="chrome")
            xml = ("<group " + " ".join(k + "=" + quoteattr(v) for k, v in attrs.items()) + " />\n").encode("utf-8")
            begin, end, content = insert_element(original, nodes[0], xml)
            original = original[:begin] + content + original[end:]
        imported = argparse.Namespace(id=None, group=args.group_id)
        modified = plan_import(original, bundle, selector_id, image_rel, imported)
    else:
        node = find_element(nodes, selector_id)
        require(node["attrs"].get("version") == "2" and node["attrs"].get("type") == "simple", "只支持 Web/simple/version=2 元素")
        if args.operation == "delete":
            details = element_record(original, node)
            return original[:node["begin"]] + original[node["end"]:], dict(details, deleted=True)
        modified = original
        if bundle:
            bundle = dict(bundle, name=node["attrs"]["name"])
            modified = plan_import(original, bundle, selector_id, image_rel, argparse.Namespace(id=selector_id, group=None))
        nodes = parse_xml(modified)
        node = find_element(nodes, selector_id)
        content = modified[node["begin"]:node["end"]]
        if args.name:
            require(not any(n["tag"] == "selector" and n["attrs"].get("name") == args.name and n["attrs"].get("id") != selector_id for n in nodes), "新名称与已有元素重复")
            opening = modified[node["begin"]:node["open_end"]]
            content = edit_attribute(opening, "name", args.name) + modified[node["open_end"]:node["end"]]
        if args.group_id and args.group_id != web_group(node)["attrs"].get("id"):
            target_group = find_group(nodes, args.group_id)
            edits = [(node["begin"], node["end"], b""), insert_element(modified, target_group, content + b"\n")]
        else:
            edits = [(node["begin"], node["end"], content)]
        for begin, end, content in sorted(edits, reverse=True):
            modified = modified[:begin] + content + modified[end:]
    node = find_element(parse_xml(modified), selector_id)
    details = element_record(modified, node)
    if args.operation == "create":
        details["group_created"] = bool(getattr(args, "new_group", None))
    if bundle:
        details["expected_xpath"] = bundle["xpath_segments"]
    return modified, details


def current_project(args):
    # app.current fails if no editor is open; mutating operations independently
    # check runtime state before capture and before committing the repository.
    current = cli_call(args, "app", "current")["app"]
    args.app_id = current["app_id"]
    require(not args.expect_app or args.expect_app == args.app_id, "当前应用与 --expect-app 不一致")
    args.user_id = current_user_id(args)
    root = Path(os.environ["LOCALAPPDATA"]) / "ShadowBot" / "users" / args.user_id / "apps" / args.app_id / "xbot_robot"
    verify_open_directory(root, args.app_id, args.user_id)
    args.app_dir = str(root.resolve())
    require(json.loads((root / "package.json").read_text("utf-8-sig")).get("uuid") == args.app_id, "当前应用与磁盘工程不一致")
    return current


def direct_operation(args):
    current = current_project(args)
    root = Path(args.app_dir)
    args.direct, args.saved_existing = True, False
    if args.operation != "search":
        session = editor_session(args, opened=True)
        if session["has_unsaved_changes"]:
            cli_call(args, "app", "save", "--expect-app", args.app_id)
            args.saved_existing = True
            editor_session(args, opened=True, clean=True, check_runtime=False)
    original = (root / "selectorsV2.xml").read_bytes()
    nodes = parse_xml(original)
    if args.operation == "search":
        group_id = find_group(nodes, args.group)["attrs"]["id"] if args.group else None
        elements = [n for n in nodes if n["tag"] == "selector" and web_group(n)]
        elements = [n for n in elements if (not group_id or web_group(n)["attrs"].get("id") == group_id)
                    and (not args.id or n["attrs"].get("id") == args.id)
                    and (not args.query or args.query.casefold() in n["attrs"].get("name", "").casefold())]
        groups = [dict(id=n["attrs"].get("id"), name=n["attrs"].get("name")) for n in nodes if n["tag"] == "group" and n["attrs"].get("type") == "Web"]
        report = dict(ok=True, command="selector.search", app_id=args.app_id,
                      user_id=args.user_id, project_dir=str(root), total=len(elements),
                      offset=args.offset, limit=args.limit, groups=groups,
                      items=[element_record(original, n, args.details) for n in elements[args.offset:args.offset + args.limit]],
                      has_unsaved_changes=current.get("has_unsaved_changes"), source="saved_selector_store")
        if current.get("has_unsaved_changes"):
            report["warning"] = "当前有未保存修改；分组和定位信息来自最近保存的元素库，先 app save 可刷新查询结果"
        with Path(args.out).open("x", encoding="utf-8") as f:
            json.dump(report, f, ensure_ascii=False, indent=2)
        editor_session(args, opened=True, check_runtime=False)
        return report
    args.store_hash = digest(original)
    node = None if args.operation == "create" else find_element(nodes, args.target, args.group if args.operation == "delete" else None)
    selector_id = str(uuid.uuid4()) if node is None else node["attrs"]["id"]
    args.group_id = find_group(nodes, args.group)["attrs"]["id"] if args.group else None
    args.new_group = None
    if args.operation == "create" and args.name:
        require(not any(n["tag"] == "selector" and n["attrs"].get("name") == args.name for n in nodes), "同名元素已存在，请使用 update")
    bundle, image, dimensions, image_name = None, None, None, None
    if args.ref:
        name = args.name or (node["attrs"]["name"] if node else None)
        require(name, "新增元素需要 --name")
        mode = args.locator_mode or (element_record(original, node)["locator_mode"] if node else "regular")
        capture = str(Path(args.out).with_suffix(".capture.json"))
        command = ["web", "selector", *args.ref, "--name", name, "--locator-mode", mode, "--output", capture]
        if args.browser:
            command += ["--browser", args.browser]
        cli_call(args, *command)
        args.file = capture
    if args.file:
        bundle, image, dimensions = read_capture(args.file)
        if args.name and args.operation == "create":
            bundle["name"] = args.name
        image_name = str(uuid.uuid4()) + ".png"
    require(args.operation != "create" or bundle is not None, "新增元素需要 ref 或 --file")
    if args.operation == "create" and not args.group:
        args.group_id, args.new_group = title_group(nodes, bundle)
    image_rel = ".dev\\screenshot\\" + image_name if image_name else None
    def planner(data):
        modified, details = plan_direct(data, args, bundle, selector_id, image_rel)
        details.update(command="selector." + args.operation, app_id=args.app_id)
        return modified, details
    return apply_transaction(args, planner, image, dimensions, image_name)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("operation", choices=["create", "update", "delete", "search"])
    for name in ("cli", "shell-cli", "out", "backup-root"):
        parser.add_argument("--" + name, required=True)
    for name in ("file", "app-dir", "app-id", "target", "name", "expect-app", "query", "browser", "locator-mode"):
        parser.add_argument("--" + name)
    parser.add_argument("--id")
    parser.add_argument("--group")
    parser.add_argument("--ref", action="append", default=[])
    parser.add_argument("--details", action="store_true")
    parser.add_argument("--limit", type=int, default=50)
    parser.add_argument("--offset", type=int, default=0)
    args = parser.parse_args()
    try:
        report = direct_operation(args)
        print(json.dumps(dict(ok=True, report=report), ensure_ascii=False))
    except Exception as error:
        print(json.dumps(dict(ok=False, error=dict(code=getattr(error, "code", "SELECTOR_OPERATION_FAILED"), message=str(error))), ensure_ascii=False), file=sys.stderr)
        sys.exit(1)


if __name__ == "__main__":
    main()
