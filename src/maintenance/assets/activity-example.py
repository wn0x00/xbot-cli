# CLI-exported CodeFlow example: normalize text and write Out on the original args.
def normalize_text(text):
    """去除首尾空白；保留字符串内容，非法输入明确报错。"""
    if not isinstance(text, str):
        raise ValueError("文本必须为字符串")
    return text.strip()


def main(args):
    if args is None:
        args = {}

    text = args.get("text")
    args["result"] = normalize_text(text)
