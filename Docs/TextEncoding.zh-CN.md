# 文本编码约定与验证

- 运行时进程的标准输入、标准输出和诊断文本均使用无 BOM UTF-8 编码。
- SA 的标准输出仅承载协议消息，诊断写入标准错误流。
- 视频输入仍是原始 RGB 字节，直接写 BaseStream；错误文本按 UTF-8 读取。
- Netcode 的 `WriteValueSafe(string)` / `ReadValueSafe(out string)` 必须配对，不启用仅支持单字节字符的选项。不为统一外观擅自改变既有网络格式。
- 卡组、配置等 `.NET File.ReadAllText/WriteAllText/ReadLines` 默认 UTF-8；录像、目录缓存显式 UTF-8。不能替换为系统区域编码或用 ASCII 处理正文。录像魔数是固定 ASCII 字节，属于格式标记。
- 解码、JSON 或协议异常不得静默忽略并推进游戏；仅在服务器本地保存诊断，不把包含隐藏卡信息的消息发给对手。

## 回归

1. `python Tools/Validation/Test-TextEncoding.py` 检查项目 C# 文本进程管道缺失编码声明和 `Encoding.Default`。
2. 在 Unity 执行 `TextEncodingValidation.Run()`。
3. `DuelFetchValidation.Run()` 验证真实繁茂丘陵联机会话，包含“不可选”中文与混合卡牌印刷。

字符测试覆盖中文、日文、英文、重音、组合字符、补充平面字符、emoji、引号、反斜杠、换行。实际启动 SA 进程，核对首个请求返回的会话标识与输入完全一致。还覆盖网络字符串、录像压缩编解码及中文/日文文件路径。
