MTGB 卡图目录

安装与校验
在主菜单打开「检查更新」，选择「基础卡图包」或「完整卡图包」。
基础包优先选用中文卡面，完整包还包含更多印刷和语言版本。
游戏内下载的官方图保存在 Application.persistentDataPath/OfficialCardImages。
个人导入的异画单独保存在 Application.persistentDataPath/CustomCardImages。

手动放置
独立客户端从游戏程序旁的 CardImages 读取，Unity 编辑器使用项目根目录的 CardImages。
支持 JPG、JPEG 和 PNG。系列代码使用大写，收藏编号保留字母后缀。

  正面    CardImages/2ED/162.jpg
  背面    CardImages/ISD/51_2.jpg
  高清图  CardImages/HD/zh-CN/ALA/194.jpg

开发者批量导入
在项目根目录运行 python -B -X utf8 Tools/CardData/Import-CardImages.py --workers 12
需要 Python 3.11+、requests、Pillow 和 Tools/SaBridge/data/printing-faces.zip。
下载和匹配记录位于 .tools/card-images/。卡图不提交到 Git，也无需导入 Unity Assets。
详细说明见 Docs/CardImages.zh-CN.md。

图片来源为 https://scryfall.com/ 。卡图及游戏内容的权利归各自权利人所有。
