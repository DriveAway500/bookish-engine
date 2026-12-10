# MosaicPlus

**言語:** [English](README.md) · [Português](README_PT.md) · [Español](README_ES.md) · [简体中文](README_ZH.md) · [日本語](README_JA.md) · [Русский](README_RU.md)

> [!WARNING]
> **MosaicPlus は開発中で、現在も不安定です。** 本番環境での使用には適しておらず、データの損失や互換性のないプロジェクト変更が発生する可能性があります。テストプロジェクトとバックアップを用いてのみ使用してください。

| MosaicPlus Structure | MosaicPlus Preview |
| --- | --- |
| ![MosaicPlus Structure domain](Blueprint/assets/structure_tab.png) | ![MosaicPlus Preview](Blueprint/assets/preview_tab.png) |

MosaicPlus は、書籍やその他の長文ドキュメントを執筆、整理、組み立てるためのオフラインファーストなデスクトップアプリケーションです。

個々の Markdown ドキュメントをビジュアルキャンバス上で配置し、関係を示すラベル付き矢印で接続して、読み順を設定できます。読み順に基づいてドキュメントを一本の原稿として組み立て、全体を編集したり Markdown・DOCX にエクスポートしたりできます。

プロジェクトには固定の階層や文書種類はありません。章、場面、登場人物シート、調査メモ、脚本、世界観資料などは、すべて独立した Markdown ファイルとして管理できます。

## 主な機能

- Markdown ファイルをキャンバス上に配置し、ラベル付き矢印で接続します。
- `.md` ファイルとフォルダーで保存するため、アプリ外でも読みやすく保守できます。
- Git を使用したバージョン作成、履歴、差分、過去状態の並べて表示、以前の状態への復元に対応します。
- オフラインで動作します。Git リモートはバックアップや共同作業が必要な場合だけ使用します。
- Structure、Versions、Book の切り替え時もタブとエディターの状態を保持します。
- 読み順の設定、原稿のプレビュー、Markdown・DOCX エクスポートに対応します。

## 3つのドメイン

### Structure

プロジェクトのファイルツリーを閲覧し、フォルダー内のファイルをキャンバスに配置します。ピースは移動、サイズ変更、折りたたみ、色変更、接続が可能です。キャンバスのメタデータは `.mosaicplus/canvases/` に保存され、プロジェクトのフォルダー構造をミラーします。

### Versions

コミットメッセージ付きでバージョンを作成し、コミットグラフとファイル差分を確認し、履歴をフィルターし、別フォルダーで過去の状態を開き、以前のバージョンを復元し、Git リモートと同期できます。

### Book

プロジェクトファイルから原稿を構築し、読み順を並べ替え、レンダリングされた文書をプレビューして、Markdown または DOCX にエクスポートします。読み順の設定は `.mosaicplus/book.json` に保存されます。

## プロジェクト形式

プロジェクトは通常のディレクトリです。

```text
my-novel/
├── .mosaicplus/
│   ├── book.json
│   └── canvases/
│       ├── .canvas.json
│       ├── characters/
│       │   └── .canvas.json
│       └── chapters/
│           └── .canvas.json
├── characters/
│   └── anna.md
├── chapters/
│   ├── chapter-1.md
│   └── chapter-2.md
└── .git/
```

- Markdown ファイルには執筆内容を保存します。
- `.mosaicplus/canvases/` には位置、サイズ、色、接続、表示状態などのキャンバス JSON メタデータを保存します。
- `.mosaicplus/book.json` には読み順の設定を保存します。
- Git は標準形式で完全な履歴を保存します。
- `.mosaicplus/` は本文と一緒にコミットすることを想定したプロジェクトメタデータです。

保存とバージョン作成は別の操作です。自動保存は作業内容をディスクに書き込み、コミットは「Create version」を選択した場合だけ作成されます。読み込み後に外部でファイルが変更された場合、ディスク上のコピーを黙って上書きせず競合を報告します。

## インストールと開発

MosaicPlus は React/TypeScript と Rust を使用した Tauri デスクトップアプリです。

### 必要環境

- Node.js 18以上
- npm
- Rust 1.85以上
- Git
- Tauri/Wry と libgit2 に必要なプラットフォームパッケージ

### インストールと実行

```bash
npm install
npm run tauri dev
```

Vite 開発サーバーはポート `1420` を使用します。

### その他のコマンド

```bash
npm run dev          # フロントエンド開発サーバーを起動
npm run typecheck    # TypeScript の型チェック
npm run build        # 型チェックとフロントエンドビルド
npm run preview      # ビルドをプレビュー
npm run tauri build  # デスクトップアプリをビルド
```

バックエンドのチェック:

```bash
cd src-tauri
cargo check
cargo test
cargo clippy --all-targets --all-features
```

通常のブラウザーでも一部の画面は表示できますが、プロジェクト操作には Tauri シェルと登録済みバックエンドコマンドが必要です。

## アーキテクチャ

フロントエンドは React 18、TypeScript、Vite、Zustand、CodeMirror 6、Tailwind CSS、Radix UI、dnd-kit、Tauri IPC を使用します。ドメインコンポーネントは Tauri を直接呼び出さず、hooks または stores 経由でバックエンドへアクセスします。

Rust バックエンドはプロジェクト状態をメモリに保持し、非同期ワーカーが一時ファイル、fsync、アトミックリネームを使用してディスクへ保存します。上書き前に外部変更を確認し、保存・リネーム・削除を順序制御します。

キャンバスメタデータは `.mosaicplus/canvases/` レイアウトを使用します。プロジェクトルートは `.mosaicplus/canvases/.canvas.json` に保存され、旧形式 `<folder>/<folder>.json` はサポートされません。

## テスト

アーキテクチャ、IPC 契約、エンドツーエンドテストは `src-tauri/tests/` にあります。

```bash
cd src-tauri
cargo test
```

リポジトリのルートからフロントエンドをチェック:

```bash
npm run typecheck
npm run build
```

## プライバシーとデータ所有権

MosaicPlus は独自の同期サーバーを持ちません。データはローカルファイルに保存され、GitHub、GitLab、その他の Git リモートでバックアップや共有ができます。

独自データベースは使用しません。キャンバスメタデータは JSON、執筆内容は Markdown、履歴は標準 Git 形式です。

## ライセンス

MIT ライセンスです。詳細は `LICENSE` を参照してください。
