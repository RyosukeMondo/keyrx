# Mac で KeyRx を使う

## 初回とログイン

設定済みの Mac では「システム設定」→「プライバシーとセキュリティ」→「アクセシビリティ」で **keyrx service** をオンにします。macOS が求めた場合は本人が認証してください。許可の要求を出すのはサービス自身です。K やターミナルに許可を与える必要はありません。設定を閉じた場合は K ! →「変換の許可を設定…」で開き直せます。

K は許可と入力の安全な切れ目をバックグラウンドで確認します。許可待ちのサービスだけを必要に応じて一度起動し直します。メニューに「変換中」と表示され、詳細の取得台数が増えれば準備完了です。

ログインすると K が起動し、登録した機器だけで変換を開始します。前回「変換を一時停止」または緊急停止した場合は自動開始しません。「変換を開始」または「変換を再開」を選んでください。通常のメニュー起動や状態更新は停止中のサービスを勝手に再起動しません。

## 配列を変える

1. K →「配列をブラウザで確認・編集…」で現在の割り当てを表示します。開くだけで配列は変わりません。
2. キーと条件を選び「✎ 編集」または「⇄ 交換」→「差分を確認」。左⌘や緊急操作、基本入力、層への入口は保護されます。Mac の ⌘ は Command、⌥ は Option です。
3. 「バックアップして保存」で使用中の配列に反映します。反映できなかった場合は警告とファイルの状態を確認してください。「ひとつ前に戻す」または「↶ 復元」で控えに戻せます。新しい画面は配列ファイルの隣に最大5世代を保存します。以前の Mac 版の控えは削除せず、別の ~/.local/state/keyrx-layout に残ります。
4. 「打って確かめる」の間だけ一時的に変換を休みます。Windows の機器別登録には Raw Input を使うため、Mac では標準配列や手動入力を使います。

この Mac のブラウザだけで使うための一時アドレスです。共有や保存はしないでください。接続が切れた場合は K から開き直します。閲覧専用の入り口は keyrx-view に CLI の絶対パスのみを渡した場合です。

## 入力を止める

「変換を一時停止」で通常入力に戻せます。異常時は「緊急停止（サービスを停止）」を選ぶか、Esc を5秒長押ししてください。「K の表示だけを終了」は変換を止めません。

## 導入担当者向け

macOS 13 以降のログイン中の一般ユーザーで実行します。Xcode Command Line Tools、Rust、Node.js、pnpm、wasm-pack が必要です。ソースのルートで次を実行します。

    cd next/app
    pnpm install --frozen-lockfile
    wasm-pack build --release --target web --out-dir ../app/src/engine ../web --locked
    pnpm exec vite build --config view.config.ts
    pnpm build:viewer
    cargo build --manifest-path view-server/Cargo.toml --release --locked
    cd ../..
    sh next/os-macos/tools/bundle.sh target/mac "$SIGNING_IDENTITY"
    /usr/bin/python3 -I next/os-macos/tools/menu/setup.py --device "$KEYBOARD_NAME" --service "target/mac/keyrx service.app"

SIGNING_IDENTITY には本人の固定した Apple 開発用署名、KEYBOARD_NAME には対象機器の正確な名前を指定します。試験用の ad hoc 署名はビルドごとに許可が外れることがあります。本人の署名を指定した版への初回移行は再許可が必要です。以後は org.keyrx.service、~/Applications/keyrx service.app、同じ指定要件を維持します。署名付き本体を更新するときは停止後に --replace-service を追加します。新しい本体が既存の署名要件を満たさなければ更新を拒否します。

K は ~/Applications/KeyRx JIS、ログイン項目は ~/Library/LaunchAgents/local.keyrx.jis.menu.plist です。初回だけ同梱例を選択し、既存の設定ファイルや保持済み配列は上書きしません。K だけの更新は --service を指定せずに実行できます。

更新時は ~/.local/state/keyrx-menu/backups の日時別フォルダに変更対象を保存します。戻すには停止・終了後に manifest.json の相対パスに対応する番号の zip を別のフォルダに展開し、対象ファイルだけを元の場所へ戻します。サービスの署名が変われば macOS が本人の許可を再度求める場合があります。ログイン設定の変更は次のログイン時からです。
