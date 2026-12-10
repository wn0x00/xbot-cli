# 使用提醒:
# 1. xbot包提供软件自动化、数据表格、Excel、日志、AI等功能
# 2. package包提供访问当前应用数据的功能，如获取元素、访问全局变量、获取资源文件等功能
# 3. 当此模块作为流程独立运行时执行main函数
# 4. 可视化流程中可以通过"调用流程"的指令使用此模块

import xbot
from xbot import print, sleep
from . import package
from .package import variables as glv


def business_function(text):
    """此处为业务函数示范，可直接替换整个函数"""
    if not isinstance(text, str):
        raise ValueError("文本必须为字符串")
    return text.strip()


def test_business_function():
    # 判断当前环境是否为开发环境，非开发环境则不执行
    if "xbot_extensions" in __file__:
        return
    text = "示例"
    print(business_function(text))
    # 开发环境执行测试函数后直接终止流程，不再继续执行后续main函数操作
    exit()


def main(args):
    test_business_function()  # 调用测试函数，该函数内部会判断环境，非测试环境会跳过执行
    if args is None:
        args = {}
    args["result"] = business_function(args.get("text"))
