# prlane

[![Latest release](https://img.shields.io/github/v/release/Hiro-Chiba/prlane?label=release)](https://github.com/Hiro-Chiba/prlane/releases/latest)
[![Crates.io](https://img.shields.io/crates/v/prlane)](https://crates.io/crates/prlane)
[![Downloads](https://img.shields.io/crates/d/prlane)](https://crates.io/crates/prlane)
[![CI](https://github.com/Hiro-Chiba/prlane/actions/workflows/ci.yml/badge.svg)](https://github.com/Hiro-Chiba/prlane/actions)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![MSRV](https://img.shields.io/crates/msrv/prlane)](Cargo.toml)

**あなたのPRを、いるべきレーンへ。**

![英語表示のprlane。指摘を読み、カードが次のレーンへ移り、リポジトリを除外し、後続対応を完了にする](https://raw.githubusercontent.com/Hiro-Chiba/prlane/main/assets/demo.gif)

自分のGitHub PRの状況を確認できる、ターミナルのカンバンです。5秒ごとに確かめ、変化があるとカードが次のレーンへなめらかに移ります。

[English](README.md) · [ダウンロード](https://github.com/Hiro-Chiba/prlane/releases/latest) · [使い方ガイド](docs/usage_ja.md)

## インストール

```bash
cargo install --locked prlane
```

Rust 1.93以降が必要です。Rustなしで使うなら、[macOS・Linux・Windows向けバイナリ](https://github.com/Hiro-Chiba/prlane/releases/latest)をダウンロードできます。[詳しい手順](docs/usage_ja.md#使い始める)。

ログインは[GitHub CLI](https://cli.github.com)のものを使います。まだなら、一度だけ`gh auth login`を実行してください。

## 使い方

```bash
prlane                 # カンバンを開く
prlane demo            # サンプルデータで試す
prlane watch           # 画面なしで更新を続ける
prlane status --json   # 保存した状況をスクリプトから読む
```

| レーン | 入るもの |
| --- | --- |
| 要対応 | 未返信の指摘、CI失敗、競合、下書き、レビュー依頼が必要なもの |
| レビュー待ち | レビューかCIの完了を待っているもの |
| マージ可能 | 承認済み、CI成功、競合なし |
| 本日マージ済み | 本日マージしたもの。後続対応が残るものは翌日以降も表示 |

| キー | 操作 |
| --- | --- |
| `h` `j` `k` `l` / 矢印 / ホイール | 移動 |
| `Enter` | 詳細 |
| `o` / 題名をクリック | ブラウザで開く |
| `a` | 所属組織のみ・すべての表示を切り替える |
| `x` / `u` | リポジトリを除外・元に戻す |
| `?` | すべてのキー |
| `q` | 終了 |

エディタの横の狭い画面では、レーンを1つずつ表示します。マージ数の色は本数とともに変わり、500本で虹色になります。

<img src="https://raw.githubusercontent.com/Hiro-Chiba/prlane/main/assets/narrow.gif" width="420" alt="狭い画面で英語表示のprlane。レーンを順に見ていき、今月500本目のマージを迎える">

prlaneはGitHubを読むだけです。マージ、コメント、PRの変更はしません。

## スクリプトとAIエージェントから使う

`prlane status --json`は、手元に保存した状況を出します。GitHubには問い合わせないので、すぐに返り、レート制限にも影響しません。

```bash
prlane status --json                       # 開いているPRと、次にやること
prlane status --json web-app#142           # 1つのPRと、未返信の指摘の全文
prlane status --json --column needs_work   # 1つのレーン
```

`prlane skill`は、GitHubに問い合わせる前にここを見るよう、AIエージェントに教えるスキルを出力します。

[項目、終了コード、エージェントへの設定](docs/usage_ja.md#スクリプトとaiエージェント)。

## 設定

```bash
prlane config --exclude owner/name   # リポジトリを除外する
prlane config --animation off        # カードの動きを止める
prlane config --lang en              # 英語で表示する
```

## Contributing

機能追加のアイデア、挙動の改善、不具合の報告・修正を歓迎しています。[Issue](https://github.com/Hiro-Chiba/prlane/issues)や[Pull Request](https://github.com/Hiro-Chiba/prlane/pulls)でお気軽にご提案ください。開発時は[CONTRIBUTING.md](CONTRIBUTING.md)（英語）をご覧ください。

<details>
<summary>詳しく見る</summary>

[すべてのキーと設定](docs/usage_ja.md) · [変更履歴](CHANGELOG.md) · [設計](docs/architecture.md) · [リリース手順](docs/releasing.md)

</details>

[MIT license](LICENSE).
