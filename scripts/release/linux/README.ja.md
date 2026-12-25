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

1. キーボードの正確な名前を調べます。

       keyrx devices

2. どのキーボードを使うかを書き、サービスを起動します（起動時の自動実行はまだ設定しません）。

       sudo mkdir -p /etc/keyrx
       echo 'KEYRX_KEYBOARD="正確な名前"' | sudo tee /etc/keyrx/$USER.conf
       sudo systemctl start keyrx@$USER

3. `keyrx` コマンドにサービスの場所を教えます（画面のほうは自動で見つけます）。

       export KEYRX_SOCKET=/run/keyrx-$USER/control.sock

   毎回設定するには、`export` を外し、ユーザー名をそのまま書いた行を
   `~/.config/environment.d/keyrx.conf` に入れて、ログインし直します。

## 最初の設定ファイル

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

しばらく問題なく使えたら `sudo systemctl enable keyrx@$USER` で自動起動にします。

## キー入力を読めるのは誰か

キーボードを読むのはサービスだけです。自分を `input` や `keyrx` グループに入れないで
ください。入れると、あなたのすべてのプログラムがキーを読み書きできるようになります。
記録（`keyrx why` 用）は、Enter と Space を押し続けたときだけ始まります。記録中は、
あなたのどのプログラムもその内容を取り出せます。

## 以前の keyrx_daemon

このパッケージは以前のものに手を加えません。プログラム、ユニット、フォルダー、
ソケットの名前はすべて別です。

- 同じキーボードで両方を動かさないでください。
- 以前のものが `/etc/udev/rules.d/99-keyrx.rules` を入れている場合、その規則が
  `/dev/uinput` を `uinput` グループにするため、新しいサービスは開けません。古い規則は
  そのままにして、サービスにもそのグループを与えます。

      sudo systemctl edit keyrx@$USER
      # 次を追加:
      #   [Service]
      #   SupplementaryGroups=uinput

## アンインストール

    sudo apt remove keyrx-app keyrx-service    # 設定は残る
    sudo apt purge keyrx-service               # キーボードの指定なども消す

`~/.config/keyrx-next` の設定ファイルはどちらの場合も残ります。不要なら自分で削除して
ください。

## ソースとライセンス

GNU AGPL バージョン 3 以降。このファイルと同じ場所の SOURCE に、このバージョンの
ソースの入手先があります。同梱している他のソフトは THIRD-PARTY-LICENSES にあります。
