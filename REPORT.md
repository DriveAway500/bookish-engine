# Relatório de bugs e problemas

## Conclusão principal: build frontend bloqueado

O problema confirmado está no typecheck executado antes do Vite. O script `build` em [package.json](package.json) executa `tsc --noEmit && vite build`. A configuração em [vite.config.ts](vite.config.ts) define o alias `@` para `src`, mas [tsconfig.json](tsconfig.json) não declara `baseUrl`/`paths` para o TypeScript. Como resultado, o `tsc` não resolve imports usados por quase todo o frontend (`@/state`, `@/app/App`, `@/backend`, entre outros) e encerra o comando antes que o `vite build` seja chamado.

**Evidência:** `npm run build` falhou no `tsc --noEmit`. O log contém erros `TS2307` de módulos `@/...` não resolvidos, além de erros derivados de membros e parâmetros sem tipo. Como [src-tauri/tauri.conf.json](src-tauri/tauri.conf.json) configura `beforeBuildCommand` como `npm run build`, o build normal do Tauri fica bloqueado nessa etapa e não atualiza/empacota o frontend por esse fluxo.

**Isolamento:** `npx vite build` concluiu e gerou `dist/index.html`, CSS e JavaScript. Isso confirma que o Vite resolve os imports e transforma os assets quando o typecheck é ignorado. O bundle JavaScript tem cerca de 1,06 MB e produz um aviso de chunk grande; é um ponto de desempenho, não a causa da ausência da interface.

**Correção a considerar:** declarar no `tsconfig.json` o mesmo alias que já existe no Vite, por exemplo `baseUrl: "."` e `paths: { "@/*": ["src/*"] }`, e então rodar novamente `npm run build`. O relatório não aplica essa correção.

**Distinção importante:** a falha observada é um build que termina antes de empacotar a aplicação. Se um binário anterior chega a abrir uma janela completamente branca, esse sintoma ainda precisará ser verificado no WebView depois de corrigido o build; não encontrei, na inicialização React ou no código Rust de entrada, uma falha que explique por si só o primeiro render.

## Outros bugs confirmados

1. **Alta: plugins nativos não configurados.** [src/platform/dialog.ts](src/platform/dialog.ts) chama `@tauri-apps/plugin-dialog`, mas não há `tauri-plugin-dialog` nas dependências Rust de [src-tauri/Cargo.toml](src-tauri/Cargo.toml), nem permissão `dialog` em [src-tauri/capabilities/default.json](src-tauri/capabilities/default.json). O plugin `opener` está como dependência, mas [src-tauri/src/lib.rs](src-tauri/src/lib.rs) não o registra com `.plugin(tauri_plugin_opener::init())`. Abrir/criar/clonar projeto e abrir/revelar caminhos podem falhar quando acionados. **Não impede o render inicial.**

2. **Alta: clone indisponível na tela inicial.** [src/state/project.ts](src/state/project.ts) chama `gitApi.clone` antes de abrir o projeto clonado. O handler [src-tauri/src/modules/ipc/commands/git.rs](src-tauri/src/modules/ipc/commands/git.rs) chama `require_project()` antes de clonar, mas nesse fluxo ainda não existe projeto aberto; a operação falha antes de iniciar o clone.

3. **Alta: checkout paralelo tenta criar o worktree duas vezes.** [src-tauri/src/modules/git/git2_impl.rs](src-tauri/src/modules/git/git2_impl.rs) chama `repo.worktree(name, dest, ...)` duas vezes seguidas com o mesmo nome e destino. A segunda tentativa pode retornar erro após a primeira já ter criado o worktree, fazendo a operação parecer falha mesmo com o diretório criado.

4. **Média: criar pasta não cria o diretório pai no disco.** [src/state/project.ts](src/state/project.ts) implementa `createFolder` criando `untitled.md` dentro da pasta. O backend enfileira a escrita, e [src-tauri/src/modules/persist/worker.rs](src-tauri/src/modules/persist/worker.rs) chama `write_atomic`; essa função cria o arquivo temporário dentro do pai em [src-tauri/src/modules/fs/atomic.rs](src-tauri/src/modules/fs/atomic.rs), mas não cria o diretório pai. Em uma pasta nova, a persistência falha porque o caminho ainda não existe.

## Escopo e validação

- Revisados os pontos de entrada, bootstrap, stores, integração IPC e configuração de build do frontend, além do código em `src-tauri/src`.
- Executados `npm run build` e `npx vite build` como verificações de compilação; nenhum teste foi executado.
- `npm run build` falhou no typecheck; `npx vite build` passou isoladamente. Não foi executado build Rust/Tauri nem validada uma janela já empacotada.
