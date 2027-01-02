# Linux の keyrx

keyrx はキーの働きを変えるソフトです（レイヤー、単押しと長押し、キーボードごとの設定）。
English: README.md

**インストールしただけでは、どのキーも変わりません。** キーボードを選び、自分でサービスを
起動するまで何も動きません。

## 緊急時: 元のキーボードに戻す

- **左右の Ctrl と Esc を同時に押す**、または
- **Esc だけを 5 秒押し続ける**（右 Ctrl がないキーボード向け）

`keyrx resume` で再び使い始めます。`sudo systemctl stop keyrx@$USER` でサービスを
止めます。keyrx が異常終了や停止をしても、数秒でキーボードは元に戻ります。

## インストール

Debian、Ubuntu 22.04 以降:

    sudo apt install ./keyrx-service_VERSION_amd64.deb
    sudo apt install ./keyrx-app_VERSION_amd64.deb      # 画面（任意）

tar の場合は、service の書庫にある system/README.md を見てください。

## 準備（キーボードを使うユーザーで行う）

アプリの一覧から **KeyRx** を開き、管理者のパスワードを1回入力します。これだけで
サービスが動き始め、次の起動からも自動で始まり、ブラウザに設定画面が開きます。

端末で行う場合も1回です（キーボードが複数ある時は、どれを使うか尋ねます）。

    sudo keyrx-setup
    sudo keyrx-setup --off     # 取り消す。配列のファイルは残ります

グループへの追加や udev の設定は要りません。

## 「K」のメニューと設定画面

Windows、macOS と同じ設定画面とメニューです。

- トレイのあるデスクトップ（KDE、Xfce、Cinnamon、Ubuntu の GNOME など）では「K」が出ます。
  次のサインインからも自動で出ます。
- トレイの無いデスクトップ（標準の GNOME など）では、アプリの一覧の **KeyRx** を開くと
  設定画面が出ます。右クリックで、一時停止、再開、開始、停止を選べます。

`keyrx` コマンドも画面も、サービスを自動で見つけます。`keyrx status` で状態を確認
できます。

## 設定ファイルを自分で書く場合

`~/.config/keyrx-next/profiles/first.toml` を作ります。

    version = 1

    [[keyboard]]
    match = "*"

    [keyboard.keys]
    CapsLock = "Escape"

続けて実行します。

    keyrx profiles check first
    keyrx profiles use first     # 15 秒だけ試す。何もしなければ元に戻る
    keyrx profiles keep          # 思いどおりなら残す
    keyrx status

設定の例は、このファイルと同じ場所の `examples/` にあります（.deb の場合は
/usr/share/doc/keyrx-service/examples）。

## プログラムごとのルール

ルールには、前面のプログラムを条件にできます（`app = "firefox"`）。そのために
`keyrx apps` がデスクトップセッションで動き、前面のウィンドウのプログラムの
クラス名を、あなたの keyrx サービスに伝えます。**外に出るのはクラス名だけ**で、
ウィンドウのタイトルは渡さず、ファイルにも何も書きません。`keyrx apps --show` で
名前が表示されるので、ルールに書く名前を調べられます。このルールが無効なときは
`keyrx status` が知らせます。

前面のプログラムが分からない間は、プログラムを条件にしたルールはどれも働きません。
「それ以外のプログラム」のルール（`app = "!game"`）も同じです。ゲーム以外のどこでも
働かせたいキーは、ふつうのルールとして書き、ゲームの時だけ元に戻します:

    [keyboard.keys]
    CapsLock = "LCtrl"
    [[keyboard.when]]
    app = "game"
    [keyboard.when.keys]
    CapsLock = "CapsLock"

パッケージは、このコンピューターのすべてのユーザーで、サインイン時にこれを起動
します（`/etc/xdg/autostart/keyrx-apps.desktop`）。X11、KDE、Wayland の sway、
labwc、Hyprland、river、Wayfire、niri で動きます。**Wayland の GNOME は対応して
いません**。その環境ではこれらのルールは無効です。sway と i3 は autostart フォルダーを
自分では読まないので、設定ファイルに `exec keyrx apps` を書いてください。

自分だけ無効にする（次のサインインから）:

    mkdir -p ~/.config/autostart
    cp /etc/xdg/autostart/keyrx-apps.desktop ~/.config/autostart/
    echo Hidden=true >>~/.config/autostart/keyrx-apps.desktop
    pkill -u "$USER" -f 'keyrx apps$'      # 今すぐ止める

全員分を無効にするには、`/etc/xdg/autostart` のファイルに `Hidden=true` の行を
足します。アップグレードしても残ります（sway や i3 の `exec` の行は自分で消して
ください）。

## キー入力を読めるのは誰か

キーボードを読むのはサービスだけです。自分を `uinput`、`input`、`keyrx` の
グループに入れないでください。`uinput` に入れると、あなたが動かすすべてのプログラムが
あなたの代わりにキーを打てます。`input` や `keyrx` では、すべてのキーを読んだり打ったり
できるようになります。

記録（`keyrx why` 用）が勝手に始まることはありません。キーボードで Enter と Space を
1 秒間押し続ける必要があります。始まるときは、keyrx が記録するプログラム名を画面に
通知します。**別のウィンドウに言われたからといって、この 2 つのキーを押し続けないで
ください。** 記録を読めるのはそのプログラムだけで、プログラムが終了するか 10 分たつと
記録も終わります。誰が記録しているかは `keyrx status` で分かります。`keyrx record off`、
Pause キー、画面ロック、別のユーザーへの切り替えで、記録は終わり、内容は消えます。

通知には、通知サービスのあるデスクトップ（GNOME、KDE、dunst など）が必要です。ない
場合、`keyrx record` は何も表示できなかったと知らせます。画面ロックは GNOME と KDE なら
keyrx に伝わります。小さなスクリーンロッカーは伝えないことが多いので、
`loginctl lock-session` で起動するか、ロック時に `keyrx lock` を実行させてください。

## 以前の keyrx_daemon

このパッケージは以前のものに手を加えません。プログラム、ユニット、フォルダー、
ソケットの名前はすべて別です。

- 同じキーボードで両方を動かさないでください。
- 以前のものが入れた `/etc/udev/rules.d/99-keyrx.rules` は、そのままで構いません。この
  規則は `/dev/uinput` を `uinput` グループにしますが、サービスはそのグループにも入って
  います。別の規則が第 3 のグループにしている場合は、起動時のエラーがそのファイルと
  追加すべき行を表示します。

## アンインストール

    sudo apt remove keyrx-app keyrx-service    # 設定は残る
    sudo apt purge keyrx-service               # キーボードの指定なども消す

`~/.config/keyrx-next` の設定ファイルはどちらの場合も残ります。不要なら自分で削除して
ください。

## ソースとライセンス

GNU AGPL バージョン 3 以降。このファイルと同じ場所の SOURCE に、このバージョンの
ソースの入手先があります。同梱している他のソフトは THIRD-PARTY-LICENSES にあります。
