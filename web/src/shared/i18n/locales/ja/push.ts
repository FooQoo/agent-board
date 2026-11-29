// スマホの設定にある通知の行。
export const pushJa = {
  push: {
    title: '通知',
    offBody: 'Remote Agent Projectからの連絡を、このスマホで受け取れます。',
    onBody: 'このスマホへの通知はオンです。',
    deniedBody:
      'このスマホでは通知がブロックされています。通知がなくてもRemote Agent Projectは使えます。許可するには、設定アプリで Remote Agent Project を選び、通知をオンにしてください。',
    needsDeviceBody:
      'このスマホはまだ登録されていません。PC に表示されたパスコードをもう一度入力して登録してから、通知をオンにしてください。',
    unsupportedIos:
      'iPhone で通知を受け取るには、ホーム画面に追加したアプリとして開く必要があります。共有ボタンから「ホーム画面に追加」を選び、ホーム画面の Remote Agent Project を開いてください。',
    unsupported: 'このブラウザでは通知を受け取れません。',
    enable: '通知を有効にする',
    disable: 'オフにする',
    failed: '通知の設定を変更できませんでした。もう一度お試しください。',
  },
  pushPrompt: {
    title: '通知をオンにしますか？',
    body: '成果ができたとき、アプリを閉じていてもこのスマホに通知します。',
    note: '通知する内容の変更やオフは、設定からいつでもできます。',
    later: '今はしない',
  },
};
