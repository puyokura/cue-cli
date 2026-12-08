# cue-cli

Cue（Cue+ by Manus）の非公式 CLI / MCP クライアント。Connect RPC を JSON と proto の両方で扱い、
Socket.IO のセッションを観測する。Manus / Butterfly Effect とは関係がない。

## インストール

[Releases](https://github.com/puyokura/cue-cli/releases) から OS 別のアーカイブを取得し、
中の `cue`（Windows は `cue.exe`）を PATH に置く。

```sh
cargo build --release   # ソースからビルドする場合: target/release/cue
```

## クイックスタート

```sh
cue login --confirm      # 電話番号と SMS コード。トークンは OS 標準の設定ディレクトリに保存する
cue whoami
cue doctor --live        # 状態・認証・接続先を点検する
```

## コマンド

| コマンド | 用途 | 主要フラグ |
|---|---|---|
| `login` | 電話 + SMS でログイン、`--token` で保存済みトークンを取り込む | `--token` `--base` |
| `logout` | 保存済みトークンを削除する | |
| `whoami` | 自分のユーザー情報を読む | |
| `status` | この CLI が認識している状態を出す | `--json` |
| `doctor` | 状態・認証・接続先を点検する | `--live` `--json` |
| `settings` / `region` | 公開設定と地域情報を読む（認証不要） | |
| `phone start\|verify\|password\|reset` | SMS 送信、コード交換、パスワードログイン、パスワード再設定 | `--number` `--id` `--code` |
| `mfa` | 2FA の状態、TOTP、パスキー、リカバリコード | `--flow` `--code` `--name` |
| `sessions` / `session` / `agents` | セッションとエージェントを読む | `--limit` |
| `new` / `send` / `join` / `watch` | セッション開始、投稿、購読、ストリーム観測 | `--text` `--seconds` `--frames` |
| `sandbox` | 沙箱の状態と VNC / WebRTC の URL を読む | |
| `telecom` | 対応国、通話レート、無料電話設定を読む | |
| `webdev` / `webdev-deploy` | WebDev プロジェクトの一覧・詳細、公開ドメインへのデプロイ | `--limit` `--detail` `--project` `--version` |
| `rpc` / `raw` | 任意の Connect RPC を JSON / proto で呼ぶ | `--set` `--json` `--json-file` `--bytes` |
| `discover` | 指定したメソッドのルートが存在するか調べる | |
| `coverage` | 認証後に到達できる範囲を読み取りで確認する | |
| `methods` | 同梱の RPC 目録を数える | `--list` |
| `version` / `mcp` | 版の表示、stdio の MCP サーバー | |

状態を変えるコマンドは `--confirm` が要る。対象は `login`、`phone` の全サブコマンド、
`mfa` の enable/disable/totp/passkey/codes、`new`、`send`、`webdev-deploy`、`discover`、
および読み取り接頭辞（Get/List/Search/Page/Check/Query/View/Read/User）で始まらない
`rpc` / `raw` の呼び出し。`--confirm` は値を取らず、引数の最後に置く。

| 終了コード | 意味 |
|---|---|
| 0 | 成功 |
| 1 | 実行時の失敗（サービス応答、通信、認証） |
| 2 | 使い方の誤り、`--confirm` の欠落、未知のフラグ |

## 設定・認証

トークンと接続先は OS 標準の設定ディレクトリに置く。

| OS | 保存先 |
|---|---|
| Windows | `%APPDATA%\cue-cli\` |
| macOS / Linux | `$XDG_CONFIG_HOME/cue-cli/`（未設定なら `~/.config/cue-cli/`） |

| 環境変数 | 対応フラグ | 用途 |
|---|---|---|
| `CUE_STATE` | `--state` | 状態ディレクトリ、またはトークンファイルのパスを上書き |
| `CUE_MCP_STATE` | `--state` | 同じ用途の別名。`--state` が両方より優先される |
| `CUE_BASE_URL` | `--base` | RPC の接続先を上書き |
| `CUE_WS_URL` | | Socket.IO の接続先を上書き |

認証は電話番号のみ。`cue login` が SMS コードを交換し、トークンを検証してから保存する。
`cue phone password` はパスワードで同じトークンを得る。2FA は TOTP とパスキーの両方が
`mfa` から扱える。メールと Google のログインは実装していない。

## MCP

`cue mcp` は stdio で動く MCP サーバーで、17 ツールを公開する。
`initialize` は `instructions` を返し、`ping` に応答する。

```json
{
  "mcpServers": {
    "cue": { "command": "/path/to/cue", "args": ["mcp"] }
  }
}
```

`cue_rpc` / `cue_new` / `cue_send` / `cue_discover` は CLI と同じ規則で、
状態を変える呼び出しには `"confirm": true`（真偽値）が要る。文字列 `"false"` は拒否する。
各 `tools/call` は別スレッドで走るため、遅いツールの実行中も軽いツールは待たされない。
