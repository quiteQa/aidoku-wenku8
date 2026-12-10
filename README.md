# Aidoku Wenku8 中文轻小说源（MVP）

目标站点：`https://www.wenku8.net/`

这是一个基于 Aidoku 当前 Rust Source API 的 Wenku8 文本小说源原型，章节正文使用：

```rust
PageContent::text(...)
```

因此章节会进入 Aidoku 的 **Text Reader**，不是旧式“文字渲染成图片”。

## 已实现

- 使用 Wenku8 所需的 GBK 编码搜索轻小说
- 无搜索词时读取最近更新
- 原生列表入口：全部、完结、动画化、热度排名、访问/推荐/收藏/字数排行及 14 个文库
- “网页分类”单选筛选：以上入口、五组题材标签、0–9 / A–Z 首字母，共 106 项
- 搜索与最近更新列表使用 Wenku8 官方封面地址
- 小说详情页
- 封面（多选择器 fallback）
- 作者与简介（尽力解析）
- reader.php 章节目录
- `#acontent` / `#content` 正文解析
- Aidoku Text Reader
- 使用 Aidoku 默认浏览器标识及站点 Referer
- Aidoku 内嵌 WebView 的正常网页登录
- 可选择 `wenku8.net` 或 `wenku8.cc`
- 登录后的 Wenku8 `jieqiUserInfo` Cookie 会话复用
- 两个站点分别保存 Cookie，切换站点后需要登录对应站点
- 在 Aidoku 设置页注销并清除该源的 WebView Cookie
- 数据请求与登录入口统一使用 Wenku8 的 `www` 主机

## 分类使用

### 轻小说阅读与首页

参考社区源 [哔哩轻小说](https://github.com/Aidoku-Community/sources/tree/b0197b4138facd3580086a99d4c7dc41010cc808/sources/zh.bilinovel) 和 [再漫画轻小说](https://github.com/Aidoku-Community/sources/tree/b0197b4138facd3580086a99d4c7dc41010cc808/sources/zh.zaimanhuanovel) 的设计，按 Wenku8 页面结构独立适配：

- 原生首页顶部依次显示最近更新、最新入库、排行榜、人气完本。横幅轮播最多展示 5 本书，优先使用站点宽图，其次选择作品彩页或插图章节中最贴近横幅比例的横版插画。可用宽图少于 2 张时，才用书籍封面补位。点击横幅可打开书籍详情。横向书架最多展示 12 本，带箭头的标题可打开对应分类。单个分类加载失败时提供重试入口。
- 目录识别卷标题，将卷名加入章节名称并设置卷序号；保留已有章节 URL/key 和全书章节序号，避免因本次改动主动改变书架关联。
- 详情加载完成后先显示书籍信息，再请求目录。
- 正文按照 DOM 顺序保留段落与插图；混合章节输出一份 Markdown，纯插图章节仍使用图片页。不再把全部插图移到章末，也不再混合文字页与图片页。
- 不强制指定漫画右到左阅读方向；文本样式和翻页方式由客户端选择。

建议使用 **滚动式文本阅读器** 查看正文内嵌插图。参考源注明部分 Aidoku 分页文本阅读器会忽略 Markdown 图片；内嵌图片也不保证经过图源的图片请求头处理，实际显示取决于客户端与图床。保留网站原有图片地址，不使用第三方代理。

新增正文/卷名测试：`rustc --edition=2021 --test src/novel.rs -o novel-tests` 后执行 `./novel-tests`。这些测试不替代真机验证。

依据 [Aidoku 官方资源配置文档](https://github.com/Aidoku/aidoku-rs/blob/main/book/src/ch02-01-resource-files.md)
使用 `source.json` 的列表声明、`ListingProvider` 和 `filters.json` 实现原生分类。
分类名和参数于 2026-09-06 从已登录的 Wenku8 网页核对。

打开书源后选择列表入口，或在默认列表的筛选器中选择“网页分类”。
每次打开一个网页分类，不组合文库、题材和首字母。输入书名时隐藏分类筛选并执行站内搜索。
题材分为日常系、幻想系、黑深残、人物属性和特殊属性；中文标签按 GBK 编码请求。
热度排名合并网页各榜单的书籍并去重，不提供翻页；其他分类按网页下一页链接加载。
评论、账户面板等非书籍分类页面不在列表入口中。

## 重要限制

Wenku8 当前会对部分服务器/IP 返回 403，并且部分页面可能要求登录。

本源会区分明确的 Cloudflare 验证页、普通 403、登录页和搜索限流。浏览器可以访问而 Aidoku 请求失败，并不能单凭这个现象认定是 CF 指纹问题，也可能是 Cookie 同步、域名跳转或站点限制。书源无法在后台绕过 Cloudflare 验证；请在 Aidoku 图源内打开对应站点完成验证，外部浏览器的通过状态不代表插件会话已经同步。

### 网络策略优化

参考 [LightNovelReader-For-IOS](https://github.com/komorebiiluvu/LightNovelReader-For-IOS) 的会话与限流处理，保留 Aidoku 默认 UA 和原有网页登录方式，不引入共享账号、密码保存或自动登录。

- 搜索与翻页共用 6 秒冷却时间（从上次请求结束计算，`.net` / `.cc` 共用），过快操作会提示剩余秒数，不阻塞线程；普通列表、封面及正文不受此额外冷却影响。
- 冷却时间保存在图源偏好中，是客户端尽力保护，不是跨并发请求的原子队列；服务器仍可能对账号/IP 单独限流。
- 检查最终跳转地址是否为 `login.php`，并使用最终地址解析相对链接。
- 优先识别 `cf-mitigated: challenge`；HTML 检查使用特定标题/元素，不再把正文出现“cloudflare”当作验证失败。
- 识别站点的搜索间隔提示，不把限流误报为无内容或要求重新登录。不自动重试 403、登录页和 CF 挑战。
- 保留现有按站点保存的 Cookie；此修改不保证解决 Aidoku 客户端与 WebView 的 Cookie 同步问题，也不把本地登录标记视为服务端会话验证。

网络策略回归测试可独立运行，不需要 Aidoku 运行时：

```bash
rustc --edition=2021 --test src/network_policy.rs -o network-tests
./network-tests
```

`build.sh` 会在打包前运行这些测试并检查依赖锁文件。当前 GitHub 自动发布流程仍使用原有打包校验步骤，回归测试需在发布前本地运行。测试覆盖冷却边界、时钟回拨、搜索/登录 URL 和验证页误判；仍需真机验证 Cookie 与 CF 流程。

本项目**不会绕过登录、验证码或反爬机制**。当 Wenku8 要求登录时，请在 Aidoku 中打开此源的设置，选择“登录 Wenku8”，并在官方页面内自行完成登录。源只使用该网页登录产生的 Cookie 来请求受限页面，**不会读取、保存或提交你的账号密码**。

登录完成后，Aidoku 会把所选站点的合法会话用于该站点后续请求。若切换到另一个站点，需要在设置中打开对应的登录入口重新登录；两个站点的 Cookie 会分别保存。如需清除会话，请在同一设置页选择对应站点的退出操作。由于 Wenku8 可能返回 403 或站点关闭页面，首次安装后建议分别测试两个站点的搜索、作品目录和任意章节。

## 编译

安装 Rust、WebAssembly 目标和 Aidoku 官方命令行工具：

```bash
rustup target add wasm32-unknown-unknown
cargo install --git https://github.com/Aidoku/aidoku-rs aidoku-cli
```

在本目录运行以下命令生成可安装的 `package.aix`：

```bash
aidoku package .
```

也可以直接执行仓库内置脚本；它会打包并进行发布前校验：

```bash
./build.sh
```

当前 `aidoku build` 用于构建多个已打包源组成的来源列表，并不用于打包单个源项目。

## 自动发布

推送到 `main` 分支后，GitHub Actions 会自动：

1. 为安装包生成递增的 Aidoku 书源版本号；
2. 安装固定版本的 Aidoku CLI；
3. 打包并验证 `package.aix`；
4. 生成 SHA-256 校验文件；
5. 创建新的 GitHub Release 并上传上述文件。

也可以在仓库的 Actions 页面中手动运行 `Build and release`。构建时产生的版本号只写入安装包，不会反向修改仓库，因此不会造成自动提交循环。

## 推荐测试

安装后依次验证：

1. 搜索一个确定存在的作品名；
2. 打开作品详情；
3. 查看是否能加载目录；
4. 打开任意章节；
5. 确认进入 Aidoku Text Reader；
6. 检查段落换行、中文标点、插图缺失情况。

### 已知待完善

- 更准确的“连载中 / 已完结”识别
- 分类/标签
- 作品详情页简介的精确 selector
- 正文 `<br>` 段落保留优化
- 章节内插图
- Wenku8 的繁简/编码兼容
- 更可靠的分页判断

如果测试后把 Aidoku 的报错文字或页面截图发回来，就可以继续针对实际页面把 selector 修到稳定版。
