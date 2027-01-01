# prlane

[![Latest release](https://img.shields.io/github/v/release/Hiro-Chiba/prlane?label=release)](https://github.com/Hiro-Chiba/prlane/releases/latest)
[![Crates.io](https://img.shields.io/crates/v/prlane)](https://crates.io/crates/prlane)
[![Downloads](https://img.shields.io/crates/d/prlane)](https://crates.io/crates/prlane)
[![CI](https://github.com/Hiro-Chiba/prlane/actions/workflows/ci.yml/badge.svg)](https://github.com/Hiro-Chiba/prlane/actions)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![MSRV](https://img.shields.io/crates/msrv/prlane)](Cargo.toml)

**あなたのPRを、いるべきレーンへ。**

![英語表示のprlane。レビューの指摘をコードと一緒に読み、失敗したCIを見つけ、カードが次のレーンへ移り、後続対応、表示の絞り込み、保留と続いて、今月のマージ数の色が虹色まで変わる](https://raw.githubusercontent.com/Hiro-Chiba/prlane/main/assets/demo.gif)

自分のGitHub PRを並べる、ターミナルのカンバンです。自分が動く番のPR、相手を待っているPR、もうマージできるPRがひと目で分かります。

[English](README.md) · [ダウンロード](https://github.com/Hiro-Chiba/prlane/releases/latest) · [使い方ガイド](docs/usage_ja.md)

## 特長

- **次にやることがカードに出ます。** 指摘への返信、CIの修正、レビューの依頼、マージのどれをすればよいかが分かります。
- **いつも最新です。** 5秒ごとに確かめ、変化があるとカードが次のレーンへなめらかに移ります。
- **指摘をコードと一緒に読めます。** スレッドの全文をターミナルで読み、`o`を押すと、読んでいる指摘をGitHubで開けます。
- **スクリプトやAIエージェントからも読めます。** `prlane status --json`は、GitHubに問い合わせずにすぐ返ります。
- **読むだけです。** マージ、コメント、PRの変更はしません。

## インストール

```bash
cargo install --locked prlane
```

Rust 1.93以降が必要です。Rustなしで使うなら、[macOS・Linux・Windows向けバイナリ](https://github.com/Hiro-Chiba/prlane/releases/latest)をダウンロードできます。[詳しい手順](docs/usage_ja.md#使い始める)。

ログインは[GitHub CLI](https://cli.github.com)のものを使います。まだなら、一度だけ`gh auth login`を実行してください。

## 使い方

```bash
prlane demo            # サンプルデータで試す（ログイン不要）
prlane                 # カンバンを開く
prlane watch           # 画面なしで更新を続ける
prlane status --json   # 保存した状況をスクリプトから読む
prlane conflicts       # 競合するブランチを、pushする前に見つける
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
| `Enter` | 詳細（`Esc`で戻る） |
| `n` / `N` | 詳細で、次・前の指摘か失敗したCIへ |
| `o` / 題名をクリック | ブラウザで開く |
| `a` | 所属組織のみ・すべての表示を切り替える |
| `x` / `u` | リポジトリを除外・元に戻す |
| `p` / `d` | 保留にする・後続対応を完了にする |
| `f` | 「別PRで」と言われたものの一覧 |
| `b` | 自分のブランチどうしの競合を見る |
| `?` | すべてのキー |
| `q` | 終了 |

### エディタの横に

狭い画面では、レーンを1つずつ表示します。マージ数の色は本数とともに変わり、500本で虹色になります。

<img src="https://raw.githubusercontent.com/Hiro-Chiba/prlane/main/assets/narrow.gif" width="420" alt="狭い画面で英語表示のprlane。レーンを順に見ていき、今月500本目のマージを迎える">

## スクリプトとAIエージェントから使う

`prlane status --json`は、手元に保存した状況を出すので、レート制限に影響しません。

```bash
prlane status --json                       # 開いているPRと、次にやること
prlane status --json web-app#142           # 1つのPRと、未返信の指摘の全文
prlane status --json --column needs_work   # 1つのレーン
prlane followups --json                    # レビューで別のPRに回されたもの
```

`prlane conflicts --json HEAD`は、今のブランチが、マージ先や自分のほかのブランチと競合するかを調べます。使うのは手元のgitだけで、リポジトリの中は何も変えません。[詳しい説明](docs/usage_ja.md#ブランチどうしの競合)。

`prlane skill`は、GitHubに問い合わせる前にここを見るよう、AIエージェントに教えるスキルを出力します。

[項目、終了コード、エージェントへの設定](docs/usage_ja.md#スクリプトとaiエージェント)。

## 設定

```bash
prlane config --exclude owner/name   # リポジトリを除外する
prlane config --animation off        # カードの動きを止める
prlane config --lang en              # 英語で表示する
```

画面は英語、日本語、韓国語、ポルトガル語、ロシア語、簡体字中国語に対応し、ターミナルの言語に合わせて切り替わります。日本語と英語以外の4言語は母語話者の確認を受けていないため、[訳の修正](CONTRIBUTING.md#adding-a-language)を歓迎します。

## Contributing

機能追加のアイデア、挙動の改善、不具合の報告・修正を歓迎しています。[Issue](https://github.com/Hiro-Chiba/prlane/issues)や[Pull Request](https://github.com/Hiro-Chiba/prlane/pulls)でお気軽にご提案ください。開発時は[CONTRIBUTING.md](CONTRIBUTING.md)（英語）をご覧ください。

<details>
<summary>詳しく見る</summary>

[すべてのキーと設定](docs/usage_ja.md) · [変更履歴](CHANGELOG.md) · [設計](docs/architecture.md) · [リリース手順](docs/releasing.md)

</details>

[MIT license](LICENSE).
