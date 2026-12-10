# MosaicPlus

**语言：** [English](README.md) · [Português](README_PT.md) · [Español](README_ES.md) · [简体中文](README_ZH.md) · [日本語](README_JA.md) · [Русский](README_RU.md)

> [!WARNING]
> **MosaicPlus 正处于高强度开发中，目前不稳定。** 它尚未准备好用于生产环境，可能发生数据丢失或项目格式不兼容。请仅用于测试项目，并保留数据备份。

| MosaicPlus 结构界面 | MosaicPlus 预览界面 |
| --- | --- |
| ![MosaicPlus 结构域](Blueprint/assets/structure_tab.png) | ![MosaicPlus 预览界面](Blueprint/assets/preview_tab.png) |

MosaicPlus 是一款离线优先的桌面应用，用于撰写、整理和组装书籍及其他长篇文档。

应用使用可视化画布，将独立的 Markdown 文档组织成完整的稿件。文档可以自由放置、通过带标签的箭头建立关系，并排列阅读顺序。阅读顺序决定文档如何组合为线性稿件；最终稿件可整体编辑，并导出为 Markdown 或 DOCX。

项目不受预设层级或文档类型限制。章节、场景、人物资料、研究笔记、剧本和世界观文档都是独立的 Markdown 文件，可根据项目需求自由组织。

## 功能

- 在画布上排列 Markdown 文件，并用带标签的箭头连接它们。
- 所有内容均保存为 `.md` 文件和目录，离开应用后仍可读取。
- 使用真实 Git 提供版本创建、历史记录、差异查看、旧状态并排查看和版本恢复。
- 支持离线工作；Git 远程仓库仅用于备份或协作，可选择不使用。
- 在结构、版本和书籍三个域之间切换时保留已打开的标签页和编辑状态。
- 支持设置阅读顺序、预览完整稿件，以及导出 Markdown 或 DOCX。

## 三个域

### 结构

浏览项目文件树，并将文件夹中的文件放置到画布上。文档块可以移动、调整大小、折叠、着色和连接。画布元数据保存在 `.mosaicplus/canvases/` 中，并镜像项目的目录结构。

### 版本

手动创建带提交说明的版本，查看提交图和文件差异，筛选历史，在独立目录中打开旧状态，恢复之前的版本，并与 Git 远程仓库同步。

### 书籍

从项目文件构建稿件，调整阅读顺序，预览渲染后的文档，并导出 Markdown 或 DOCX。阅读顺序设置保存在 `.mosaicplus/book.json`。

## 项目格式

项目是普通目录，例如：

```text
我的小说/
├── .mosaicplus/
│   ├── book.json
│   └── canvases/
│       ├── .canvas.json
│       ├── 人物/
│       │   └── .canvas.json
│       └── 章节/
│           └── .canvas.json
├── 人物/
│   └── 小安.md
├── 章节/
│   ├── 第一章.md
│   └── 第二章.md
└── .git/
```

- Markdown 文件保存作者的文字。
- `.mosaicplus/canvases/` 保存画布的 JSON 元数据。
- `.mosaicplus/book.json` 保存阅读顺序设置。
- Git 使用标准格式保存完整历史。
- `.mosaicplus/` 属于项目元数据，建议与正文一起提交。
- Markdown 和 JSON 文件可以用其他编辑器或 Git 客户端打开。

保存和创建版本是两项独立操作。自动保存会将修改写入磁盘；只有选择“创建版本”时才会创建提交。如果加载后，外部程序修改了文件，MosaicPlus 会报告冲突，而不会自动覆盖磁盘上的副本。

## 安装与开发

MosaicPlus 是使用 React/TypeScript 和 Rust 构建的 Tauri 桌面应用。

### 环境要求

- Node.js 18 或更高版本
- npm
- Rust 1.85 或更高版本
- Git
- Tauri/Wry 和 libgit2 所需的平台软件包

### 安装并运行

```bash
npm install
npm run tauri dev
```

Vite 开发服务器使用端口 `1420`。

### 其他命令

```bash
npm run dev          # 启动前端开发服务器
npm run typecheck    # 检查 TypeScript 类型
npm run build        # 检查类型并构建前端
npm run preview      # 预览构建结果
npm run tauri build  # 构建桌面应用
```

后端检查：

```bash
cd src-tauri
cargo check
cargo test
cargo clippy --all-targets --all-features
```

普通浏览器只能显示部分界面；项目操作需要 Tauri Shell 和已注册的后端命令。

## 架构

前端使用 React 18、TypeScript、Vite、Zustand、CodeMirror 6、Tailwind CSS、Radix UI、dnd-kit 和 Tauri IPC。领域组件不直接调用 Tauri，而是通过 hooks 或 stores 访问后端。

Rust 后端将项目状态保存在内存中，并通过异步写入工作线程使用临时文件、fsync 和原子重命名保存到磁盘。系统会检查外部修改以避免覆盖冲突，并按顺序处理保存、重命名和删除操作。

画布元数据现使用 `.mosaicplus/canvases/` 布局。项目根目录使用 `.mosaicplus/canvases/.canvas.json`；旧的 `<文件夹>/<文件夹>.json` 格式不再兼容。

## 测试

架构、IPC 合约和端到端测试位于 `src-tauri/tests/`。

```bash
cd src-tauri
cargo test
```

在仓库根目录检查前端：

```bash
npm run typecheck
npm run build
```

## 隐私与数据所有权

MosaicPlus 不提供自己的同步服务器。数据保存在本地文件中，可以通过 GitHub、GitLab 或任何其他 Git 远程仓库备份或共享。

应用不使用专有数据库：画布元数据是 JSON，正文是 Markdown，历史记录使用标准 Git 格式。

## 许可证

MIT。详情请参阅 `LICENSE`。
