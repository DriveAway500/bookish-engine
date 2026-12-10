# MosaicPlus

**Idiomas:** [English](README.md) · [Português](README_PT.md) · [Español](README_ES.md) · [简体中文](README_ZH.md) · [日本語](README_JA.md) · [Русский](README_RU.md)

> [!WARNING]
> **O MosaicPlus está em desenvolvimento intenso e ainda é instável.** Não está pronto para produção e pode ocorrer perda de dados ou alterações incompatíveis no projeto. Use-o apenas com projetos de teste e cópias de segurança.

| Estrutura do MosaicPlus | Pré-visualização do MosaicPlus |
| --- | --- |
| ![Domínio de estrutura do MosaicPlus](Blueprint/assets/structure_tab.png) | ![Pré-visualização do MosaicPlus](Blueprint/assets/preview_tab.png) |

O MosaicPlus é uma aplicação de desktop offline-first para escrever, organizar e montar livros e outros documentos longos.

A aplicação usa uma tela visual para organizar documentos Markdown individuais em um manuscrito maior. Os documentos podem ser posicionados livremente, conectados para representar relações e organizados em uma ordem de leitura. Essa ordem determina como os documentos são montados em um único manuscrito linear, que pode ser editado como um todo e exportado para Markdown ou DOCX.

Os projetos não seguem uma hierarquia ou um tipo de documento predefinido. Capítulos, cenas, fichas de personagens, notas de pesquisa, roteiros e documentos de construção de mundos são arquivos Markdown independentes que podem ser organizados conforme a necessidade do projeto.

## O que ele faz

- Organiza blocos Markdown em uma tela visual e conecta-os com setas identificadas.
- Mantém tudo em arquivos `.md` e diretórios, preservando a legibilidade fora da aplicação.
- Usa Git real para versões, histórico, diffs, abertura de estados anteriores e restauração.
- Funciona offline; um remote Git é opcional e só é necessário para backup ou colaboração.
- Preserva abas e editores ao alternar entre Estrutura, Versões e Livro.
- Permite definir a ordem de leitura, visualizar o manuscrito combinado e exportar em Markdown ou DOCX.

## Os três domínios

### Estrutura

Navegue pela árvore de arquivos e coloque os arquivos de uma pasta na tela. Os itens podem ser movidos, redimensionados, recolhidos, coloridos e conectados. Os metadados ficam em `.mosaicplus/canvases/`, espelhando a estrutura das pastas do projeto.

### Versões

Crie versões manualmente com uma mensagem de commit, consulte o grafo e os diffs, filtre o histórico, abra um estado antigo em uma pasta separada, restaure uma versão anterior e sincronize com um remote Git.

### Livro

Monte o manuscrito a partir dos arquivos do projeto, reordene a sequência de leitura, visualize o documento renderizado e exporte-o em Markdown ou DOCX. As configurações de ordem ficam em `.mosaicplus/book.json`.

## Formato do projeto

Os projetos são diretórios comuns:

```text
meu-romance/
├── .mosaicplus/
│   ├── book.json
│   └── canvases/
│       ├── .canvas.json
│       ├── personagens/
│       │   └── .canvas.json
│       └── capítulos/
│           └── .canvas.json
├── personagens/
│   └── ana.md
├── capítulos/
│   ├── capítulo-1.md
│   └── capítulo-2.md
└── .git/
```

- Os arquivos Markdown contêm a escrita.
- `.mosaicplus/canvases/` contém os metadados JSON da tela.
- `.mosaicplus/book.json` contém as configurações da ordem de leitura.
- O Git mantém o histórico no formato padrão.
- `.mosaicplus/` deve ser versionado junto com o texto.
- Os arquivos Markdown e JSON podem ser abertos em qualquer editor ou cliente Git.

Salvar e criar versões são ações separadas. O salvamento automático grava o trabalho em disco, enquanto o commit só é criado ao escolher **Criar versão**. Se uma edição externa alterar um arquivo depois de carregado, o MosaicPlus informa um conflito em vez de sobrescrever silenciosamente o arquivo em disco.

## Instalação e desenvolvimento

O MosaicPlus é uma aplicação Tauri criada com React/TypeScript e Rust.

### Requisitos

- Node.js 18 ou superior
- npm
- Rust 1.85 ou superior
- Git
- Pacotes de plataforma necessários pelo Tauri/Wry e libgit2

### Instalar e executar

```bash
npm install
npm run tauri dev
```

O servidor de desenvolvimento Vite usa a porta `1420`.

### Outros comandos

```bash
npm run dev          # Inicia o servidor frontend
npm run typecheck    # Verifica tipos TypeScript
npm run build        # Verifica tipos e gera o build
npm run preview      # Previsualiza o build
npm run tauri build  # Gera o aplicativo desktop
```

Verificações do backend:

```bash
cd src-tauri
cargo check
cargo test
cargo clippy --all-targets --all-features
```

Um navegador comum pode renderizar partes da interface, mas as operações de projeto precisam do shell Tauri e dos comandos registrados.

## Arquitetura

O frontend usa React 18, TypeScript, Vite, Zustand, CodeMirror 6, Tailwind CSS, Radix UI, dnd-kit e IPC do Tauri. Os componentes de domínio não chamam o Tauri diretamente; passam por hooks ou stores.

O backend Rust mantém o estado em memória e usa um worker assíncrono para gravações em disco por meio de arquivos temporários, fsync e renomeação atômica. Ele valida alterações externas antes de sobrescrever arquivos e mantém operações como salvar, renomear e excluir em uma ordem definida.

Os metadados das telas agora usam `.mosaicplus/canvases/`. A raiz do projeto usa `.mosaicplus/canvases/.canvas.json`, e o formato antigo `<pasta>/<pasta>.json` não é compatível.

## Testes

Os testes de arquitetura, contrato IPC e jornada ponta a ponta ficam em `src-tauri/tests/`.

```bash
cd src-tauri
cargo test
```

No diretório raiz, para verificar o frontend:

```bash
npm run typecheck
npm run build
```

## Privacidade e propriedade dos dados

O MosaicPlus não possui um servidor de sincronização próprio. Os dados ficam em arquivos locais e podem ser compartilhados ou respaldados por qualquer remote Git, como GitHub ou GitLab.

Não há banco de dados proprietário: os metadados da tela são JSON, a escrita é Markdown e o histórico é Git padrão.

## Licença

MIT. Consulte `LICENSE` para mais detalhes.
