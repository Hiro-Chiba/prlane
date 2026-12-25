# prlane

[![Latest release](https://img.shields.io/github/v/release/Hiro-Chiba/prlane?label=release)](https://github.com/Hiro-Chiba/prlane/releases/latest)
[![Crates.io](https://img.shields.io/crates/v/prlane)](https://crates.io/crates/prlane)
[![Downloads](https://img.shields.io/crates/d/prlane)](https://crates.io/crates/prlane)
[![CI](https://github.com/Hiro-Chiba/prlane/actions/workflows/ci.yml/badge.svg)](https://github.com/Hiro-Chiba/prlane/actions)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![MSRV](https://img.shields.io/crates/msrv/prlane)](Cargo.toml)

**あなたのPRを、いるべきレーンへ。**

![カードが「私の作業待ち」から「レビュー待ち」へ移るprlane](https://raw.githubusercontent.com/Hiro-Chiba/prlane/main/assets/demo.gif)

自分のGitHub PRを見張る、ターミナルのカンバンです。5秒ごとに確かめ、変化があるとカードが次のレーンへなめらかに移ります。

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
prlane demo            # 架空のデータで試す
prlane watch           # 画面なしで更新を続ける
prlane status --json   # 保存した状況をスクリプトから読む
```

| レーン | 入るもの |
| --- | --- |
| 私の作業待ち | 指摘、CI失敗、コンフリクト、下書き、レビュー依頼がまだのもの |
| レビュー待ち | レビューかCIの完了を待っているもの |
| マージできる | 承認済み、CI成功、コンフリクトなし |
| マージ済み 今日 | 今日マージしたもの。「別PRで」の宿題が残るものは翌日以降も |

| キー | 操作 |
| --- | --- |
| `h` `j` `k` `l` / 矢印 / ホイール | 移動 |
| `Enter` | 詳細 |
| `o` / 題名をクリック | ブラウザで開く |
| `x` / `u` | リポジトリを除外・元に戻す |
| `?` | すべてのキー |
| `q` | 終了 |

prlaneはGitHubを読むだけです。マージ、コメント、PRの変更はしません。

## スクリプトとAIエージェントから使う

`prlane status --json`は、手元に保存した状況を出します。GitHubには問い合わせないので、すぐに返り、利用枠も使いません。

```bash
prlane status --json                       # 開いているPRと、次にやること
prlane status --json web-app#142           # 1つのPRと、返事待ちの指摘
prlane status --json --column needs_work   # 1つのレーン
```

[項目、終了コード、CLAUDE.mdやAGENTS.mdに貼れる説明文](docs/usage_ja.md#スクリプトとaiエージェント)。

## 設定

```bash
prlane config --exclude owner/name   # リポジトリを除外する
prlane config --animation off        # カードの動きを止める
prlane config --lang en              # 英語で表示する
```

## Contributing

機能追加のアイデア、挙動の改善、不具合の報告・修正を歓迎しています。[Issue](https://github.com/Hiro-Chiba/prlane/issues)や[Pull Request](https://github.com/Hiro-Chiba/prlane/pulls)でお気軽にご提案ください。開発時は[テスト手順](docs/testing.md)をご覧ください。

<details>
<summary>詳しく見る</summary>

[すべてのキーと設定](docs/usage_ja.md) · [変更履歴](CHANGELOG.md) · [設計](docs/architecture.md) · [リリース手順](docs/releasing.md)

</details>

[MIT license](LICENSE).
