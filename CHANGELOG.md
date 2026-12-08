# CHANGELOG

## 0.1.2 — 2026-12-08

配布バイナリの不具合修正と、公開リポジトリの構成整理。

### 変更点

- `methods` と `methods --list` が配布バイナリで常に失敗する問題を修正した。RPC 目録を
  実行時に読んでいたため、作者のビルドディレクトリが無い環境では `No such file or directory`
  になっていた。目録をバイナリへ埋め込み、ファイルを読まないようにした。
- 単一パッケージをルート直下の `src/` へ移し、`crates/cue-cli` の入れ子を廃止した。
  `cargo build --release` が取得直後のツリーでそのまま通る。
- 検証スクリプトと解析メモ（`tests/`・`tools/`・`docs/`）を追跡から外した。公開物は
  製品コード、`README.md`、`LICENSE`、`CHANGELOG.md`、ビルドとリリースの設定だけにした。
- `README.md` をインストール、クイックスタート、コマンド、設定と認証、MCP の 5 節に
  書き直した。記載したコマンドはすべて実バイナリで起動を確認した。
- `LICENSE` を公式テンプレートと同一の本文に置き換えた。
- 改行を LF に統一し、`.gitattributes` で固定した。

### 新機能

- なし。挙動の追加は行っていない。

### 注意点

- `methods` の出力は目録のパスではなく `"inventory": "embedded"` を返す。
- `--help` に `mfa` の `--flow`・`--code`、パスキーの `--name`、`methods` の `--list` を
  追記した。引数の受け付けは 0.1.1 から変わらない。
- 0.1.1 以前のバイナリは `methods` が失敗する。この版で解消する。
- 未検証の範囲は 0.1.1 と同じ。Linux と macOS のバイナリはビルドと起動確認のみで、
  本ホスト（Windows）での実行試験はしていない。

## 0.1.1 — 2026-11-26

安全性と操作性の修正版。0.1.0 の `--confirm` は「動詞の一覧に載っているものだけ」を
止めていたため、一覧に無い書き込みが素通りしていた。判定を反転し、読み取りの一覧に
載っているもの以外はすべて状態変更として扱う。サービスが新しい動詞を追加しても、
コードを直さない限りゲートが漏れない。

### 変更点

- **`--confirm` の判定を反転**。`Get`/`List`/`Search`/`Page`/`Check`/`Query`/`View`/`Read`/
  `User` で始まるメソッドだけを読み取りとし、それ以外は `--confirm` を要求する。
  これで `ResetSSHPassword`、`Restart`、`AcceptInvite`、`VerifyEmail`、`SendCuePhoneCode`、
  `RegenerateRecoveryCodes` などが止まる（0.1.0 では止まらなかった）。
- **MCP `cue_rpc` も同じゲート**。状態変更メソッドは `"confirm": true` を要求する。
  0.1.0 では MCP 経由だけゲートを迂回でき、`instructions` の「迂回できない」という記述が
  実装と食い違っていた。
- **本文による判定を撤去**。`--json` の本文に `updatedAt` のような語が含まれるだけで
  読み取りが `--confirm` を要求し、しかも `--set` / `--json-file` / `--json -` では
  同じ本文が検査されなかった。判定はメソッド名だけにする。
- `phone reset` と `mfa codes` をゲート対象に追加（前者はパスワード変更、後者は
  リカバリコードの再発行で、印刷済みのコードを無効化する）。
- `new` と `send` もゲート対象に追加（実セッションを作り、クレジットを消費する）。
  MCP の `cue_new` / `cue_send` も同じ規則で、`"confirm": true`（真偽値）を要求する。
- `login`（対話・`--token` の両方）と `phone` の全サブコマンドもゲート対象に追加。
  ログインも資格情報の書き込みであり、「ログインだけだから」を例外にすると
  `--confirm` の抜けが生まれる。
- `discover` をゲート対象に追加（呼び出し元が指定したメソッド名を POST するため）。
- `--confirm` は値を取らず、**最後の引数**でなければならない。`--confirm false`、
  空の値、`--confirm "$ANSWER"` はいずれも拒否する。単語の拒否リストではなく形の規則に
  したので、未設定の変数展開でゲートが開く事故が起きない。
- MCP の `cue_discover` もゲート対象（CLI の `discover` と同じ規則）。
- 読み取り接頭辞で始まるが資格情報や書き込み可能な URL を返すメソッド
  （`GetSessionFileUploadUrl` / `GetHelpCenterToken` / `GetEditSpaceSiteCode` など）は
  読み取り扱いにしない。`GetBackupSuggestion` は公開読み取りなので除外する。
- 状態パスが使えないとき（空の環境変数など）は「トークンが無い」ではなく
  その理由を返す。`status` は `state_error` として同じ理由を含める。
- コマンド後の `-h` もヘルプとして扱う（`webdev-deploy ... -h` が実行されていた）。
- 不明なコマンドは `--help` 付きでも終了 2（誤字をヘルプ成功として扱わない）。
- 空の `CUE_STATE` / `CUE_MCP_STATE` はエラー（既定ディレクトリへの暗黙フォールバックをやめた）。
  ただし `--state` が指定された場合はそれが優先され、空の環境変数は無視される。
- `/pkg.Service/Method` 形式を受け付ける（ヘルプと MCP schema が両形式を案内していた）。
- メソッド名の検査を強化：`#`・`?` を含む、または `/` が 2 つ以上あるパスは
  「読み取り」と判定しない。0.1.1 の途中版では `…/DeletePasskey#/Get` が
  読み取りに見えて実行されていた。
- `--help` はゲートより先に処理する（`mfa disable --confirm --help` が実際に
  2FA を無効化していた）。
- `--confirm=false` は確認とみなさない。素の `--confirm` だけが確認になる。
- 空の `--state` はエラー（既定ディレクトリへの暗黙フォールバックをやめた）。
- `status` はトークンが無いときに「保存済み」と書かない。`doctor` は `base` が
  http(s) URL でない場合に `fail` を返す。
- 値の無いフラグ（`--limit` だけ等）を「既定値で実行」ではなくエラーにする。
  `--json` は `doctor`/`status` ではスイッチ、`rpc` では値必須として扱う。
- `--state=DIR` をコマンド前でも受け付ける（`--state DIR` と同義。0.1.0 では
  `unknown command: --state=…` になっていた）。
- `doctor`/`status` が保存済みの `base` を尊重するようにした（0.1.0 は既定の接続先を
  点検していたため、`login --base` した環境では別ホストを検査していた）。
- `doctor` は失敗時に終了コード 1 を返す。`status` は状態ディレクトリを作らない。
- `doctor` の `state` 項目がトークン欠如を `warn` として報告する（常に `ok` では点検にならない）。
- 通信失敗・5xx は `identity` を `warn` とし、再ログインを促さない。4xx のみ `fail`。

### 新機能

- `doctor [--live] [--json]`：状態・認証・接続先を 6 項目で点検する。`--live` で実サービスまで往復。
- `status [--json]`：この CLI が認識している状態を返す。
- MCP ツール `cue_doctor` / `cue_status`、`initialize` の `instructions`、`ping` 応答。
- `rpc` が `--set key=value`、`--json-file PATH`、`--json -`（stdin UTF-8）を受ける。
  Windows PowerShell 5.1 が引用符を壊す環境でも本文を渡せる。
- `--flag=value` 形式。`--text='-- leading dashes'` のように値がダッシュで始まる場合に必要。
- 状態パスは `--state` > `CUE_STATE` > `CUE_MCP_STATE` > OS 既定。ディレクトリ指定とファイル指定の
  両方を受け、ファイル指定時はそのファイルをトークンとして扱う。
- `methods --list` が目録を全件返す。`methods` はホスト絶対パスを出さない。

### 注意点

- **`--confirm` の既定が厳しくなった**。読み取りの一覧に無い `rpc`/`raw` は
  `--confirm` なしで拒否される。`Get`/`List` 等で始まらない読み取り系が将来現れた場合は、
  `body.rs` の `READ_PREFIXES` に追加する。判定を「読み取りの許可リスト」にしているのは、
  新しい書き込みが既定で止まる方向に倒すため。
- 未検証は 0.1.0 から変わらない：沙箱の VNC 画面転送、telecom の実番号契約、
  webdev 以外のデプロイ、cloud_pc の解除（`StripeCloudComputerCancel`）、TOTP 登録
  （サーバが 400279 で拒否）、パスキー登録の完了（端末の認証器が要る）、
  Unix の 0700/0600（Windows ホストのため未実行、CI で実測）。詳細は `docs/coverage.md`。
- `mfa codes` はリカバリコードを再発行する。`--confirm` を要求するが、実行すると
  印刷済みのコードは無効になる。

## 0.1.0 — 2026-11-23

最初の公開版。主要面を実サービスに対して実測した上で公開する。
実測済み・未検証・不可の区別は `docs/coverage.md` にある。

### 変更点

- `cue` CLI（Rust）を追加。Connect RPC を JSON と proto の両方で扱える。
- 対話ログイン `cue login`（電話番号 + SMS コード）を追加。
- `cue phone start|verify|password|reset`、`cue mfa ...`、`cue join`、`cue send`、
  `cue watch`、`cue coverage`、`cue discover` を追加。
- `cue telecom`: 対応国・通話レート・無料電話設定・履歴の読み取り。- `cue webdev-deploy --project <id> --version <vid>`: WebDev プロジェクトを公開ドメインへデプロイする（外部公開を伴う明示コマンド）。- `cue webdev --detail <id>`: チェックポイント（versionId）を含む詳細。- `cue webdev [--limit n]`: WebDev プロジェクトの一覧（読み取り専用）。- `cue sandbox <session_id>`: 沙箱の sandboxId / 状態 / VNC / WebRTC の URL を読む（読み取り専用）。- `cue new --text`: セッション ID をローカル生成して新規セッションを開始する（サーバは ID を発行しない）。- `cue mcp`: stdio の MCP サーバー。`initialize` / `tools/list` / `tools/call` を実装し、11 ツールを公開する。遅いツールが読み取りループを塞がない。- Socket.IO（Engine.IO v4）クライアントを実装。`join_session` と `user_message` を送出し、
  `chat` / `chatDelta` / `statusUpdate` / `liveStatus` を受信する。

### 新機能

- RPC 目録 401 本（APK 由来 252 + 実行時発見 149）。出所を分けて 2 ファイルに記録。
- 404/401 オラクルによるルート存在判定（`cue discover`）。
- 実測に基づくプロトコル仕様 `docs/protocol.md`、認証状況 `docs/auth-status.md`、
  再現手順 `docs/probe-log.md`。

### 注意点

- **未検証（環境）**: Unix の 0700/0600 設定は Windows ホストのため未コンパイル・未実行（CI の Linux ジョブで実測される）。
- **未検証（機能）**: 沙箱の中の操作は通るが VNC の画面転送は未達（ブリッジが password を要求し、発行元が公開面に無い）、telecom の実番号契約、webdev のデプロイ、
  cloud_pc の生成、2FA の TOTP 登録（サーバが 400279 で拒否）、パスキー登録の完了（端末の認証器が要る）。
- 認証は電話 + SMS のみ実測済み。メールは Turnstile、Google は実トークンが前提で未検証。
- 本リポジトリは非公式の独立実装。サービスの規約は利用者自身の責任で確認すること。

















