# リモートアクセス

既定では、サーバーに接続できるのは同じマシンからだけです。スマホや、tailnet上のほかの端末のブラウザは、Tailscale Serveを通してAgent Boardのアプリそのものを、合言葉のsessionの背後で開きます。接続は`serve`プロセスの中にあり、カンバンの**設定**、`agboard setup remote`、`agboard serve --monitor tailscale`で操作します。利用者向けの設定手順は[リモートアクセスのガイド](../../guide/watch/remote-access.md)、経路は[入口のルート](../reference/remote-routes.md)にあります。保護の概要は[セキュリティモデル](./security.md#the-tailscale-entrance)にまとめています。

## 全体の構成

```mermaid
flowchart LR
    Phone["tailnet上の<br/>スマホ"] -->|HTTPS| TS["tailscale serve<br/>ポート443"]
    TS --> Entry["入口<br/>127.0.0.1"]
    Entry --> Shared["共通の索引・<br/>監視・イベント"]
    Local["ローカルのリスナー<br/>127.0.0.1"] --> Shared
```

- `tailscale serve`が、このマシンの`ts.net`の名前でHTTPSを終端し、入口へ転送します。インターネットに公開するFunnelは使わないので、アドレスに届くのはtailnet上の端末だけです。
- 入口は、接続が起動と停止を行う専用のループバックのリスナーです。ローカルのリスナーと同じ`serve`プロセスで動き、ライフサイクルのガード、FileStoreの索引とreader、監視、`changed`のbroadcast、[ランプ](./server-and-ui.md#lamp)のボードを共有します。`serve.json`にはローカルのポートだけを残すので、CLIとHookは影響を受けません。
- [プロジェクトのドキュメント](../reference/web-api.md#プロジェクトのドキュメント)のルートと、ランプの読み取り（`GET /api/lamp/sessions`と`GET /api/lamp/stream`）は、カンバンのそのほかのAPIと同じく、sessionの背後で入口から配信します。PC上でプログラムを起動する`docs/open`は配信しません。
- ローカルのリスナーと入口は別の面です。ローカルのリスナーは自身のHost・Origin・トークンの確認を保ちます。入口は、自身の検査（Host・session・Origin・CSRF）を先に行うので、ローカル用のガードを外したサーバーのルーターを配信し、そのページはトークンを持ちません。接続設定のAPI、`POST /api/notify`、`POST /api/lamp/events`、`docs/open`はローカルのリスナーにだけあります。

## 接続

接続は、サーバーの状態が持つ`MonitorConnections`（`src/server/monitor_connection/`）という一つの監督役が管理します。保存した設定、ライフサイクルの状態、合言葉、動作中の入口を持ちます。

| 状態 | 意味 |
| --- | --- |
| `disabled` | 有効ではない。既定。 |
| `starting` | Tailscaleを確かめ、Serveを有効にしている。 |
| `ready` | 公開アドレスが確定し、入口が要求を受け付ける。 |
| `failed` | 直近の開始に失敗した。`failure`にコードが入る。 |
| `stopping` | 入口とsessionを閉じている。 |

状態の型には`needs_config`と`reconnecting`もあり、APIとダイアログはこれを理解しますが、監督役がこの状態にすることはありません。

- **開始。** 明示した開始（ダイアログの接続ボタンか`--monitor tailscale`）だけが入口を有効にします。ダイアログを開くだけでは開始しません。開始は、先に設定を有効として保存します。保存に失敗したら何も開始しません。
- **復元。** `serve`の起動時に保存した設定が有効なら、監督役は裏で接続を開始するので、サーバーはすぐに応答します。設定の行を読めなければ`config_unreadable`で`failed`にし、PCの入口は維持します。コマンドラインの開始は保存した設定より優先され、失敗すると`serve`は終了コード1で終わります。コマンドが起動したサーバーも保存した接続を復元し、接続が開始中・接続済み・停止中の間は自分で止まりません。止めたいときは、PCで接続を止めます。
- **開始のやり直し。** 入口が動いている間の開始は、古い入口を閉じ、新しい合言葉を作り、古いsessionとイベントストリームを終えてから、新しい入口を`ready`にします。
- **停止。** 停止は入口を無効にし、開いているイベントストリームを終え、設定を無効として保存します。ダイアログではこれを**一時停止**と呼び、**再開**は開始です。停止しても[登録済みの端末](#登録済みの端末)は残るため、再開すると、登録済みのスマホは合言葉なしで戻ってきます。合言葉とsessionをディスクへ書くことはありません。

## Tailscaleの入口 {#the-tailscale-entrance}

コネクターは`src/server/monitor_connection/tailscale.rs`の`TailscaleConnector`です。

- **確認。** コネクターは`tailscale`コマンド（`PATH`にあるもの、なければ`/Applications/Tailscale.app/Contents/MacOS/Tailscale`）を探し、`tailscale status --json`を実行します。公開アドレスは`https://`に`Self.DNSName`（末尾のドットを除く）を続けたものです。ツールが見つからない（`tailscale_not_installed`）、バックエンドの状態が`Running`でない（`tailscale_not_logged_in`）、tailnetでHTTPS証明書が有効でなく`CertDomains`が空（`tailscale_https_disabled`）のときは、失敗コードを出して始めず、Tailscaleの設定も変えません。
- **Serve。** まず`tailscale serve status --json`を読みます。すでにポート443でHTTPSを配信しているものがあれば、`tailscale_serve_busy`として開始を断り、何も変えません。ほかのプログラムの入口を置き換えることはありません。なければ`tailscale serve --bg --https=443 http://127.0.0.1:<port>`を実行します。portは入口のループバックのportで、ここでの失敗は`tailscale_serve_failed`です。ツールの呼び出しにはどれも5秒の制限があり、引数は固定で、シェルは通しません。Serveの設定の変更は直列に行い、変更した接続の印を付けます。そのため、開始の途中で止められた接続が、新しい接続の設定を変えることはありません。
- **停止。** 接続を落とすと、専用のスレッドで`tailscale serve --https=443 off`を実行します。実行するのは、その接続がまだ入口を持っているときだけです。停止はこれを最長2秒待ちます。Serveの設定はそれまでTailscaleが保持するため、サーバーが異常終了すると残ることがあります。次の開始で置き換わり、手動では`tailscale serve --https=443 off`で消せます。
- **Host。** Serveは受け取ったHostをそのまま、443ではportなしで渡します。入口は、このマシンの`ts.net`の名前だけを受け付けます。
- **信用しないもの。** Serveは`X-Forwarded-*`と`Tailscale-User-Login`を付けます。入口のportにはこのPCのほかのプログラムも届くため、これらのヘッダーは何も証明せず、本人確認には読みません。入る方法は合言葉と登録済みの端末だけです。
- **アドレスごと。** 登録済みの端末と通知の購読は公開アドレスに属します。`ts.net`の名前が変わると、スマホは新しい端末になります。合言葉をもう一度入れ、通知をもう一度有効にします。

## 保存先

| 内容 | 保存先 |
| --- | --- |
| `enabled`、`revision` | `agboard.db`の`app_documents`にある`monitor_connection`行。アプリの内部の行。[共有ファイル](../reference/files.md#monitor-connection-settings)を参照。 |
| スマホの合言葉とその間違いの回数、アプリsession、CSRFトークン | 一回の起動の間、メモリーだけ。 |
| 登録済みの端末（id、ラベル、origin、2つの時刻、端末トークンのSHA-256ダイジェスト） | `agboard.db`の`app_documents`にある`remote_devices`行。1つのトランザクションで置き換える。生の端末トークンは保存しない。[共有ファイル](../reference/files.md#登録済みの端末)を参照。 |
| 配信の台帳（どの端末に何を送ったか） | `agboard.db`の`app_documents`にある`push_ledger`行。[共有ファイル](../reference/files.md#プッシュ配信の台帳)を参照。 |
| Web Pushの購読（端末ごとのendpointと鍵）とVAPID鍵ペア | `agboard.db`の`app_documents`にある`push_subscriptions`行と`vapid_key`行。[共有ファイル](../reference/files.md#web-pushの購読)を参照。 |
| 言語とカラーテーマ | `agboard.db`の`preferences`行。PCまたはスマホからの保存で書き込む。[共有ファイル](../reference/files.md#表示設定)を参照。 |

設定は、コマンドラインの`agboard setup remote --enabled true`からも保存できます（コードは`src/server/monitor_connection/settings.rs`で、`agboard setup`の任意の手順と共有しています）。サーバー自身の`ConfigStore`を使うので、ダイアログとコマンドが食い違うことはなく、サーバーが動いていなくても使えます。`agboard show remote`は保存した設定と接続の状態を示し、`--project`を付けて接続が準備済みなら、スマホのアドレスと合言葉も示します。

動いているサーバーは設定をメモリに持つため、コマンドラインからの保存は必ず`revision`を進めます。監督役は、状態の読み取り、設定の保存、開始に答える前に、保存した`revision`と自分が持つ`revision`を比べます。違っていれば保存した設定のほうが新しいので、`enabled`を取り込みます。設定を書くものは、サーバーもコマンドも、読み込みから保存まで排他ロック（データ領域の`.internal/`にある`monitor-connection.lock`）を持ち、サーバーは状態のロックを持ったまま設定を読むので、二つの保存が同じ`revision`を土台にすることはありません。すでに動いている接続には触れないので、コマンドラインからの保存は次の開始から使われます。

## 認証と書き込みの保護

要求は、次の三つの層を順に通った場合だけカンバンに届きます。

1. **Host。** 入口は、接続が準備済みで、`Host`が公開HTTPSアドレスとちょうど一致する（`Host`ヘッダーが一つで、ポートも付かない）要求だけを受け付けます。それ以外は理由を示さない同じ403を返します。ループバックのポートを開いたブラウザは`Host`がループバックのアドレスなので、これに含まれます。転送ヘッダーやメソッド上書きのヘッダーは信頼しません。Hostの確認は、要求がTailscale経由で届いたことを証明しません。[防げないこと](./security.md#防げないこと)を参照してください。
2. **合言葉とsession。** ページの殻と静的ファイルには最初の層だけが必要です。それ以外はsessionなしでは配信せず、sessionは`POST /api/remote/unlock`でだけ始まります。
   - *合言葉。* 起動のたびに、OSの乱数源から4桁の合言葉（`0000`〜`9999`）を偏りなく作り、連続した間違いの回数とともにメモリーに置きます。PCがこれを見るのは、接続が`ready`の間のローカルの状態API、`--project`を付けた`agboard show remote`、`serve`の起動行です。ファイル、ログ、`serve.json`、ページ、エラー、スマホ向けの応答には一切書きません。
   - *unlock。* 本文はJSONの`{"code":"1234"}`で、公開Originとの完全一致と`Sec-Fetch-Site: same-origin`が必要です。まだsessionがないため、CSRFトークンは要りません。コードは定時間で比較します。正しければ、Cookie`agboard_remote_session`（`Secure; HttpOnly; SameSite=Lax; Path=/`、最長12時間。この起動と公開アドレスに結び付く）を発行し、回数を0に戻し、CSRFトークンを返します。あわせて、2つ目のCookie`agboard_remote_device`で[端末を登録](#登録済みの端末)します。間違っていれば403 `unlock_failed`で、どれだけ近かったか、残り何回かは示しません。
   - *制限。* 連続5回目の間違いまでは403です。それ以降は、正しい合言葉を含むすべての試行が429 `unlock_locked`になり、何も発行しません。新しく起動し直したときだけ、新しい合言葉と数え直した回数になります。ヘッダーや本文の不備（Originがない、JSONでない本文）で拒否された要求は推測ではないため、数えません。
   - *session。* `GET /api/remote/session`は、有効なsessionとそのCSRFトークンを知らせます。sessionがなくても、有効な`agboard_remote_device`のCookieがあれば、ここで合言葉なしに新しいsessionを開きます。どちらもなければ401 `session_required`を返します。そのほかの`/api/`の経路は有効なsessionが必要で、なければ401 `session_required`です。イベントストリーム（`/api/events`と`/api/lamp/stream`）は、sessionの終了、接続の終了、5分の経過で終わります（ページは再接続します）。
3. **書き込みのガード。** あらゆる変更（編集、移動、表示設定の保存など）には、公開Originとの完全一致、`Sec-Fetch-Site: same-origin`、`X-Agboard-Csrf`のCSRFトークンも必要です。

4桁の合言葉は、意図的に小さな秘密です。10,000通りしかなく、5回までの制限と、起動ごとに変わる合言葉で守ります。アカウントでのサインインより弱い守りです。防げないことは[セキュリティモデル](./security.md#防げないこと)にまとめています。

変更は、サーバー自身のハンドラーを通り、PCからの変更と同じくプロジェクトのロックの中で確かめます。表示設定のハンドラーが受け付けるのは`locale`と`theme`だけで、PCの`preferences`行に書き、開いているサーバーのイベントストリームに`preferences`イベントを送ります。

合言葉とsessionの値が、静的なJSやCSS・manifest・APIの応答・`serve.json`・ログに現れることはありません。すべてのHTMLと機密性のあるAPIは、`Cache-Control: no-store`・`Referrer-Policy: no-referrer`・`X-Content-Type-Options: nosniff`と、スクリプトと接続を自分自身に限り`frame-ancestors 'none'`を持つCSPを返します。内容で名前が決まりトークンを含まないスクリプトとスタイルシートは、代わりにimmutableでキャッシュします。

## 登録済みの端末

正しい合言葉でスマホを登録するので、合言葉が必要なのは、sessionごと・起動ごとではなく、スマホごとに1回です。登録はsessionとは別です。sessionは短く、メモリーにだけあります。登録は長く、一時停止・再起動・再接続のあとも残ります。

- **資格情報。** 正しい合言葉で、入口はランダムな256ビットの端末トークンを作り、Cookie`agboard_remote_device`（`Secure; HttpOnly; SameSite=Lax; Path=/`、`Max-Age`は400日。ブラウザが保持できる最長）として設定します。サーバーが保存するのはSHA-256のダイジェストだけで、id（`dev_`と16桁の16進数）、`User-Agent`から作るラベル（例: `iPhone / Safari`）、登録した公開origin、作成と最終確認の時刻を添えます。有効な端末Cookieをすでに送るブラウザは、二重に登録しません。保持するのは最大32台で、最後に使われてから最も長いものから外します。登録を保存できなかったときも、スマホはsessionを得て、次回は合言葉を求められます。
- **戻ってくる。** `GET /api/remote/session`に有効なsessionがなくても、要求が、この公開originで登録されているダイジェストの端末Cookieを持っていれば、入口は新しいsession（unlockと同じ12時間のsessionとCSRFトークン）を開き、端末Cookieを更新して、時刻を記録します。ページは読み込みのたびと、401のあとに、まずこれを行う（`RemoteGate`）ので、sessionが終わったあとも、一時停止と再開のあとも、PCの再起動のあとも、合言葉なしでスマホは戻ります。従来どおり`Sec-Fetch-Site: same-origin`の確認が必要です。合言葉の試行はしないため、5回の制限を使うことも、すり抜けることもありません。別の公開originに送られた端末Cookieは、何にも一致しません。
- **登録の解除。** PCのダイアログは、端末の一覧（`GET /api/monitor-connections/devices`）と1台の削除（`DELETE /api/monitor-connections/devices/{id}`）を持ちます。どちらもローカルのリスナーにだけあります。削除は、先に記録を消し、その端末のために開いたsessionをすべて終わらせ、その端末の開いているイベントストリームに知らせてすぐに終わらせます。スマホの次の要求は401になり、端末Cookieは何にも一致せず、合言葉を求められます。
- **登録が変えないこと。** 新しい端末には、これまでどおり、現在の起動の合言葉と同じ制限が必要です。一時停止や停止の間は、登録済みかどうかにかかわらず、入口は何も配信しません。登録を保存できずに合言葉だけで開いたsessionには端末がなく、自分の時間か接続の終了でだけ終わります。

なくしたり盗まれたりした登録済みのスマホは、PCで削除するまで登録されたままです。[防げないこと](./security.md#防げないこと)を参照してください。

## Web Pushの購読

ホーム画面にカンバンを追加したスマホは、Web Pushを購読できます。外部の通知アプリやアカウントを使わずに、PCから後でそのスマホへ通知するためです。このセクションは購読の受け取りを扱います。何をいつ送るかは[Web Pushの配信](./notifications.md#web-pushの配信)にあります。

- **アプリの外枠。** 入口は`GET /manifest.webmanifest`（`/`から始まるスタンドアロンのアプリ）と`GET /sw.js`（Service Worker）を、ページの外枠と同じくsessionなしで返します。ページはマニフェストとApple用のアイコンをリンクします。アイコンは背景が白の不透明な画像（`/home-icon-180.png`、`-192`、`-512`。`scripts/dev/generate-home-icons.mjs`で作成）です。iOSは透明なアイコンを黒で塗りつぶすためです。Workerは何もキャッシュせず、fetchにも応答しません。`push`イベント（JSONの`{title, body, url, tag}`）に対して通知を表示し、通知をタップすると、ペイロードの`url`でカンバンを開くか前面に出します（別originのアドレスは無視）。ページがWorkerを登録するのは、入口でsessionが開いたあと、セキュアコンテキストの場合だけです。
- **鍵。** 必要になった最初のときに、PCはP-256のVAPID鍵ペアを`ring`で作り、`agboard.db`の`app_documents`にある`vapid_key`行に保存します。公開鍵は購読のためにスマホへ渡し、秘密鍵は返さず、送信側が`PushStore::vapid_signer`を通して読むだけです。鍵の行を失うと新しい鍵ペアを作り、古い鍵での購読はプッシュサービスに拒否されるので破棄します。
- **購読。** タップのあと（許可のダイアログにはユーザー操作が必要）、ページは許可を求め、公開鍵で`PushManager.subscribe`を呼び、結果を`PUT /api/remote/push/subscription`に送ります。PCは端末idごとに1件を`push_subscriptions`行に保存し、古いものは置き換えます。PCが受け付けなかった場合、ページはブラウザ側の購読も取り消します。登録済みの端末を持たないsessionは購読できません。このルートは409 `device_required`を返し、ページはスマホをもう一度登録するよう案内します。
- **検証。** endpointは名前付きホストの`https`アドレスで、IPアドレス・ドット無しのホスト・認証情報は不可、2048文字までです。`p256dh`は`0x04`で始まる65バイト、`auth`は16バイトで、どちらもパディング無しのbase64urlです。本文は4 KiBまでです。
- **購読の終わり。** スマホ側でオフにできます（`DELETE /api/remote/push/subscription`）。PCで端末の登録を解除すると、その購読も一緒に削除します。`MonitorConnections::push_subscriptions`も、一覧を返す前に端末がなくなった購読（端末の一覧が満杯で押し出されたものなど）を破棄します。行はディスクにあるので、PCの再起動や一時停止のあとも購読は残ります。
- **送信側向け。** `MonitorConnections::push_subscriptions()`が送信先（`device_id`・`endpoint`・`p256dh`・`auth`・`created_at`）を返し、`push_store().vapid_signer()`がVAPIDヘッダーに署名する`ring`のECDSA P-256鍵ペアを返します。`public_origin()`は、接続がreadyの間だけ公開アドレスを返し、それ以外は`None`です（その間は何も送りません）。プッシュサービスがendpointに404か410を返したら、スマホが購読を取り消したということなので、送信側は`push_store().unsubscribe_endpoint(device_id, endpoint)`で削除します。送信中にスマホが購読を作り直していた場合、その新しい購読は残ります。

利用者向けの手順は[リモートアクセス](../../guide/watch/remote-access.md#notifications)にあります。

## 入口から使うAgent Boardのアプリ

- `/`のページは、サーバー自身のページ（`web/index.html`）を、空のトークンで描画したものです。同じバンドルがウィンドウの幅でPCのカンバンとスマホの画面を出し分けるので、入口に別のアプリは要りません。[ランプ](../../guide/watch/lamp.md)の画面も同じアプリにあります。
- トークンのないページは、読み込み時に`GET /api/remote/session`を呼びます（`web/src/app/remote/`の`RemoteGate`）。sessionがなければ合言葉の画面（`ConnectionStateView`）を表示し、カンバンはマウントしないので、何も読み取りません。合言葉は`POST /api/remote/unlock`へ送り、Cookieはサーバーが設定し、CSRFトークンはメモリにだけ保ちます（`web/src/shared/api/http.ts`の`setCsrfToken`）。
- 書き込みはすべて`authHeaders()`を送ります。ページにトークンがあればサーバーのトークン、なければ`X-Agboard-Csrf`です。カンバンへの要求が一つでも401を受けると、CSRFトークンを消して合言葉の画面に戻ります。
- 入口は、サーバーのルーターをもう一つ組み立て（`api::remote_router`）、ローカルのHostガードと書き込みガードとローカル専用の経路を外して、入口の検査の背後で配信します。クライアントが送った`X-Agboard-Token`はそこに届く前に取り除くので、この面でサーバーのトークンには役割がありません。
- `/monitor`と`/monitor/`以下のすべてのパスは、sessionの有無にかかわらず、入口でもローカルのリスナーでも404を返します。

PCのダイアログ、そのQRコード、`--project`を付けた`agboard show remote`が示すスマホのアドレスは、サーバーのルートにプロジェクトをクエリで付けた`https://<host>/?project=<ProjectId>`です。Agent Boardのアプリは、PCと同じく`?project=`からプロジェクトを選びます。

成果一件へのリンクは、このクエリに`&task=<id>&result=<version>`を足したものです。合言葉の画面はその場に表示されるので、解錠してもアドレス全体が残り、カンバンはそのタスクを成果タブで開きます。[成果のリンク](../reference/remote-routes.md#成果のリンク)を参照してください。

## 取得と復帰

スマホの画面は、定期的なポーリングを使わずに最新のデータを表示します。最新と確認できない場合は、データが古い可能性を明示します。この画面はAgent Board自身のデータ層から描画するので、PCのカンバンと同じSummaryとDetailの経路を読み、同じ`/api/events`のストリームに従います。ストリームは[変更の通知](./notifications.md)、失敗時の画面の振る舞いは[サーバーと画面](./server-and-ui.md#画面での失敗時の振る舞い)を参照してください。

- **データの不備。** SummaryのProblemsは表示へ渡します。HTTP 200でも問題が一つでもあれば`partial`にします。読めたタスクだけをレーンに並べてタブの件数に数え、データに不備があると案内します。外したタスクを0件として数えることはありません。データの不備だけでは、再試行・ポーリング・再接続をしません。
- **鮮度**は`loading`・`syncing`・`fresh`・`stale`・`partial`・`error`のいずれかです。表示が`fresh`になるのは、ストリームが接続済みで、Summaryを問題なく取得し、heartbeatが期限内のときだけで、接続が開いているだけでは足りません。ストリームが止まった状態で手動のGETが成功したら、取得済みだが自動更新は止まっていると表示します。最後の全体取得の時刻は、問題のない完全な取得でだけ進めます。
- **可視性。** ページが隠れている間は、ストリームとheartbeatの確認を止めます。再び見えたときは、すぐに取り直して再接続します。GETは10秒でタイムアウトし、再試行は1・2・5・10・30秒と間隔を延ばし、隠れている間は止めます。
- **順序。** `agentStatusChangedAt`は実行状態が変わった時刻、`taskStatusChangedAt`はDoneの並び順です。相対時刻は1分ごとに更新することがありますが、そのタイマーが取得を起こすことはありません。
- 準備が終わるまでは読み込み中と表示し、プロジェクトやタスクが0件であることと、通信の失敗を区別します。取得した本文や件数を`localStorage`やサービスワーカーに保存することはありません。
