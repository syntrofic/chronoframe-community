# Syntrofic 公益相册

公益版基于上游 v1.3.1 的 Console 和 Gallery 页面，使用 Rust 管理多用户相册。[上游源码](https://github.com/HoshinoSuzumi/chronoframe/tree/970f21c0c8766fd5be66385a131a92260ada3ce2) · [许可证](../../LICENSING.md)

## 运行

在 `apps/community-api` 中对照 [`.env.example`](.env.example) 设置进程环境：

```sh
cargo build --locked
./target/debug/chronoframe-community-api
```

从仓库根目录启动 Nuxt 前端：

```sh
pnpm install --frozen-lockfile
pnpm --filter @chronoframe/webgl-image build
pnpm exec nuxt dev apps/community-web
```

生产前端使用 `pnpm exec nuxt build apps/community-web` 构建，再运行 `node apps/community-web/.output/server/index.mjs`。图库、照片预览与后台直接挂载仓库内的上游 ChronoFrame 页面。后台使用同一套总览、照片表格、上传抽屉、相册选图与任务队列。前端通过 `NUXT_COMMUNITY_API_ORIGIN` 指定 Rust 服务地址，默认 `http://127.0.0.1:18330`。Nuxt 同源转发账户 API 和站点级认证 API。审核模块从内网直连 Rust 的 `/internal/review/**`。

| 路径 | 用途 |
| --- | --- |
| `/` | 项目介绍，访客点击「登录或注册」进入统一认证，已登录用户可手动进入自己的图库 |
| `/{user}/` | 个人图库 |
| `/{user}/photos/{photo}` | 照片预览 |
| `/{user}/albums/` | 个人相册列表 |
| `/{user}/globe` | 拍摄地图，精确坐标仅对本人可见 |
| `/{user}/albums/{album}` | 单个相册，按分享与审核状态判定访问权限 |
| `/{user}/manage/` | 上游后台总览，显示本人照片、最近动态和配额 |
| `/{user}/manage/photos` | 照片表格、上传抽屉、文字编辑和审核状态 |
| `/{user}/manage/albums` | 相册表格、选图、新建和编辑 |
| `/{user}/manage/queue` | 查看本人的上传处理与审核任务 |
| `/{user}/api/**` | 个人图库与管理 API，`/console/**` 适配上游后台页面 |
| `/api/auth/**` | 站点级登录、回调、会话和退出 |
| `/u/{accountId}/…` | 旧分享链接跳转到用户名路径 |

个人空间支持上游的照片筛选、排序、分享和分步引导。站点可以通过 Nuxt 环境变量 `NUXT_PUBLIC_GALLERY_MAP_STYLE` 指定自部署的 MapLibre 样式 URL。相册后台会在审核完成后自动更新名称、说明和封面。已通过审核的缩略图会在后台生成 ThumbHash，用于图片加载前的色彩占位。

### Casdoor

在 Casdoor 应用绑定名为 `github` 和 `google` 的登录方式，并登记回调 `https://gallery.example.org/api/auth/callback`。把 `CASDOOR_ISSUER` 设为发现文档中的精确 `issuer`，例如 `https://id.example.org`。再注入 `CASDOOR_CLIENT_ID`、`CASDOOR_CLIENT_SECRET` 和 `CHRONOFRAME_PUBLIC_ORIGIN`。

访客点击首页「登录或注册」按钮后访问 `/api/auth/login` 进入 Syntrofic 统一认证（支持邮箱注册、GitHub、Google 等），登录与注册方式统一在 Casdoor 应用内管理。服务跳转到 Casdoor 的 OIDC 授权入口，由 Casdoor 显示登录选项。Casdoor 完成身份验证后把授权码返回给图库，Rust 使用 PKCE、state 和 nonce 验证登录。

已验证的 `(issuer, sub)` 对应一个内部 UUID，供照片归属、相册归属和配额使用。账号首次分配路径时会采用可用的 Casdoor 用户名，统一为小写。保留名或重名使用稳定的 `member-…` 路径。浏览器会话通过 HTTPS Cookie 传递。主动选择登录并完成授权后进入 `/{user}/`。再次打开站点首页时仍展示项目介绍。退出使当前相册会话失效。

本地测试可显式设 `CHRONOFRAME_ALLOW_DEV_SESSIONS=true`，再运行 `./target/debug/chronoframe-community-api issue-dev-session demo` 并把令牌填入首页的开发会话表单。真实服务使用默认关闭的开发会话配置。

## 上传与显示

公益站后台显示账号自己的数据。运行监控、存储配置和站点级设置由站点运维管理。修改照片或相册后，后台保留审核状态，访客继续看到已批准版本。

- `POST /{user}/api/uploads?name=…` 接收原始文件和 UUID 格式的 `Idempotency-Key`，立即返回 `202`、任务 ID 和查询地址。原图最长暂存在任务队列中，Rust 在发给图片服务前提取 EXIF、尺寸和原始大小，再把原图写入 S3 的 `sources/` 前缀并提交转换任务。图片服务接收任务后，Rust 清空队列里的源文件；转换完成后，Rust 下载 WebP 成品写入 S3，再删除 `sources/` 下的原图。
- 输出限制为 WebP 且最多 2,800,000 字节。详情页分别读取拍摄信息和 WebP 的现有尺寸及体积，精确 GPS 仅对照片所有者可见。处理失败会释放上传名额。待审、驳回、待删除都占用名额，删除成功后释放。每账号最多 2666 张，多个相册引用同一张照片只占一个名额。
- `GET /{user}/api/library` 返回本人照片、文字草稿、已通过版本和处理状态。`PUT /{user}/api/photos/{id}` 编辑照片名称和说明。`GET/POST /{user}/api/albums` 查询和创建相册，`PUT/DELETE /{user}/api/albums/{id}` 编辑或删除相册。通过 `POST /{user}/api/albums/{id}/photos` 可将本人照片追加到相册草稿，重复请求只保留一份关联。
- 首次展示照片需要图片审核和文字审核均通过。用户后台会在图片审核期间显示独立的图片占位，并在名称、说明未通过前用文字占位。有旧版时保留其展示，新文字版本经批准后再替换。删除相册保留照片，相册默认私有。开启访客访问需要审核，关闭分享立即生效。
- 升级时，历史上传记录的名称迁入文字待审队列。已经审核过的图片保留原图片结果。已压缩且缺少原图的历史照片可能没有完整的原始拍摄信息。

若图片服务持续不可用，超过转换器幂等记录保留期的任务进入 `submission_unknown`，仍计入额度，待维护人员核对以避免重复写入。

## WebP、缩略图与并发

主图、缩略图和头像均以私有对象保存在 S3 兼容存储中，浏览器只经 Rust 读取，不直接访问存储。后端从原始图片提取拍摄信息，再提交主图转码。审核读取主图对象的完整字节。图片通过后，从同一主图异步派生最长边 720 像素的有损 WebP，验证大小不超过 200,000 字节。列表、选图和相册封面读取缩略图。查看器读取最多 2,800,000 字节的主图。两种资源共用相册可见性和文字审核条件。已有成品可用 `chronoframe-community-api backfill-thumbnails` 补图，重复执行按照片 ID 去重。

转换器接受 JSON `POST /v1/jobs`，用 `source: {bucket, key}` 指定 S3 中的原图或主图，成品只在图片服务保留 30 分钟，由 Rust 取回后写入 S3。两个任务分别使用持久化的幂等键。缩略图压缩参数为 `{"max_bytes":200000,"max_edge":720,"first_quality":78}`。图片服务需要用只读密钥读取 `CHRONOFRAME_S3_BUCKET`，并在其 `IMAGE_S3_GRANTS` 中为本项目凭据开放该 bucket 的 `CHRONOFRAME_S3_PREFIX` 前缀。

`CHRONOFRAME_CONVERSION_CONCURRENCY` 和 `CHRONOFRAME_REVIEW_CONCURRENCY` 默认均为 48，后者分别用于图片和文字队列。缩略图默认 8 路。队列收到通知立即领取工作，重启后根据数据库租约恢复。转换器可按像素、格式、可用内存和项目配额控制实际运行数，审核按下游的 Retry-After 调度。

## 对象存储

| 变量 | 默认值 | 说明 |
| --- | --- | --- |
| `CHRONOFRAME_S3_ENDPOINT` | 必填 | S3 端点，形如 `http://127.0.0.1:9000`，使用路径风格寻址 |
| `CHRONOFRAME_S3_REGION` | `us-east-1` | SigV4 签名区域 |
| `CHRONOFRAME_S3_BUCKET` | 必填 | 私有 bucket |
| `CHRONOFRAME_S3_PREFIX` | 空 | 键前缀，空或以 `/` 结尾 |
| `CHRONOFRAME_S3_ACCESS_KEY_ID`、`CHRONOFRAME_S3_SECRET_ACCESS_KEY` | 必填 | 读写密钥，也可用 `_FILE` 变量指向文件 |

键布局：成品为 `<前缀><object_id>.webp`（主图、缩略图、头像相同），转换中的原图为 `<前缀>sources/<任务 ID>`。数据库仍只保存 `object_id`。

从旧版图片服务迁移时，用图片服务仓库的 `scripts/export_objects.py` 把私有对象导出到 `<bucket>/<credential_id>/<object_id>.webp`，再把 `CHRONOFRAME_S3_PREFIX` 设为 `<credential_id>/`。已有的 `object_id` 无需改写，`backfill-thumbnails` 同样适用。本版本必须与只读 S3 原图的新版图片服务同时上线。

## 异步审核合同



上传后先提取原图信息，再转为并保存私有 WebP。启用自动审核后，新上传在转码时同时满足 `2,800,000` 字节和 `10,000` 个 32×32 像素块的限制，需求超出时由图片服务等比缩小。部署时使用支持 `compression.max_32px_blocks` 的共享图片服务版本。审核直接读取并提交这份最终 WebP，`Content-Type: image/webp`。已有超尺寸成品保留待审，后台提示重新上传。

图片和文字使用独立的并发队列。审核任务 ID 持久化，轮询遵循 `Retry-After`。服务返回「合格」或「不合格」后才更新状态；暂时不可用或任务过期会重试，输入被服务拒绝时仍保留待审并显示原因。自动提交的文字包括照片和相册的标题、说明、标签、评分、相册路径及展示的拍摄文字。精确 GPS、用户标识和关联照片 ID 留在应用内。

可选的手动领取接口使用 `CHRONOFRAME_REVIEW_TOKEN` 对应的 Bearer 令牌。

| 方法 | 路径 | 行为 |
| --- | --- | --- |
| POST | `/internal/review/claims` | 领取图片审核任务，得到 `id`、`lease`、`expires_at`、`bytes`、`width` 和 `height` |
| GET | `/internal/review/claims/{id}/{lease}/content` | 五分钟租约内读取私有 WebP |
| POST | `/internal/review/claims/{id}/{lease}/result` | 回传图片决定 |
| POST | `/internal/review/edits/claims` | 领取文字或相册设置审核任务，得到版本 `id`、`lease`、`type`、`target_id`、`content` 和 `source` |
| POST | `/internal/review/edits/claims/{id}/{lease}/result` | 回传指定版本的决定 |

`type` 为 `photo` 或 `album`。照片任务带名称、说明及去除精确坐标的原图信息，相册任务带名称、说明、访客访问开关和照片 ID。任务为空返回 `204`。回传 JSON 为 `{"decision":"approved"}` 或 `{"decision":"rejected","reason":"…"}`，成功返回 `204`。重复的同一决定幂等。租约过期可重新领取，过期或已被替换的任务无法修改现行版本。未配置审核时，提交状态保持待审。

## 验证

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
IMAGE_TEST_URL=http://127.0.0.1:18182 python3 tests/smoke.py
IMAGE_TEST_URL=http://127.0.0.1:18182 python3 tests/automatic_review.py
```

冒烟测试会在指定的独立图片服务实例注册测试凭据，请将实例指向临时数据目录。
