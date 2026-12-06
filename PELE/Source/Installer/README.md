# P.E.L.E Installer

Windows installer for **P.E.L.E** and our **Risk of Rain 2** translation packs.
Instalador para Windows do **P.E.L.E** e dos nossos pacotes de tradução de **Risk of Rain 2**.

![Downloads](https://img.shields.io/github/downloads/Jaosnake/ror2-multi-language-pack/PELE-Installer.exe?label=downloads)

## ⬇ [Download PELE-Installer.exe](https://github.com/Jaosnake/ror2-multi-language-pack/releases/latest/download/PELE-Installer.exe)

[All versions / Todas as versões](https://github.com/Jaosnake/ror2-multi-language-pack/releases) · [Changelog](CHANGELOG.md) · [Report a bug / Reportar erro](https://github.com/Jaosnake/ror2-multi-language-pack/issues/new)

## ⚠ Windows SmartScreen warning / Aviso do SmartScreen

The `.exe` is not code-signed yet, so Windows may warn you the first time. This is how to run it:

1. Download `PELE-Installer.exe` from the link above. If the browser warns about the download, open the warning's menu and choose **Keep**.
2. Open the file. A blue window says **"Windows protected your PC"**.
3. Click **More info**.
4. Click **Run anyway**.

O `.exe` ainda não é assinado, então o Windows pode avisar na primeira vez. Para executar:

1. Baixe o `PELE-Installer.exe` pelo link acima. Se o navegador avisar sobre o download, abra o menu do aviso e escolha **Manter**.
2. Abra o arquivo. Uma janela azul diz **"O Windows protegeu o computador"**.
3. Clique em **Mais informações**.
4. Clique em **Executar assim mesmo**.

**Optional check / Conferência opcional:** in PowerShell, run `Get-FileHash PELE-Installer.exe -Algorithm SHA256` and compare with the SHA-256 on the [release page](https://github.com/Jaosnake/ror2-multi-language-pack/releases/latest). / No PowerShell, rode o comando e compare com o SHA-256 da página da versão.

If Windows 11 **Smart App Control** blocks it with no "Run anyway" button, install with a mod manager instead (do not turn the protection off for this). / Se o **Controle Inteligente de Aplicativos** bloquear sem o botão de executar, instale pelo gerenciador de mods (não desligue a proteção por causa disto).

## 🇺🇸 English

### What it does
- Finds Thunderstore Mod Manager and r2modman profiles, Steam and Epic game folders, or a folder you choose.
- Installs, updates, checks, uninstalls and restores P.E.L.E.
- Installs the missing dependencies of P.E.L.E when you ask, from Thunderstore, with exact versions pinned by SHA-256.
- Finds your installed mods and installs their translation packs from this repository.
- Makes a backup before changing anything. Close the game and the mod manager first.
- Updates itself when you click the button.
- 24 languages.

### Privacy
- On start it reads `mods/PELE/latest.json` and `mods/index.json` (and their signatures) from this GitHub repository. Packs, P.E.L.E and new installer versions come from GitHub. Dependencies come from Thunderstore, only when you ask. Those sites see your IP address, like any download.
- No telemetry, no account, nothing about your computer is sent.
- Settings, logs, backups and the music file stay in `%LOCALAPPDATA%/PELE-Installer/`.

### Verify what you download
- Each release lists the SHA-256 of `PELE-Installer.exe`. In PowerShell: `Get-FileHash PELE-Installer.exe -Algorithm SHA256`.
- The release `.exe` is built by [GitHub Actions](../../../.github/workflows/installer.yml) from this folder.
- `mods/index.json` and `mods/PELE/latest.json` are signed with Ed25519. The public key is built into the installer; the private key is never on GitHub.
- Hashes of the ZIPs: [`mods/SHA256SUMS.txt`](../../../mods/SHA256SUMS.txt).

### Uninstall
Use **Uninstall** in the last step to remove P.E.L.E. To remove the installer itself, delete the `.exe` and the folder `%LOCALAPPDATA%/PELE-Installer/`.

## 🇧🇷 Português

### O que ele faz
- Encontra os perfis do Thunderstore Mod Manager e do r2modman, as pastas do jogo na Steam e na Epic, ou uma pasta que você escolher.
- Instala, atualiza, verifica, desinstala e restaura o P.E.L.E.
- Instala as dependências que faltam quando você pede, do Thunderstore, com versões exatas conferidas por SHA-256.
- Encontra os mods instalados e instala os pacotes de tradução deles a partir deste repositório.
- Faz backup antes de mudar qualquer coisa. Feche o jogo e o gerenciador de mods antes.
- Atualiza a si mesmo quando você clica no botão.
- 24 idiomas.

### Privacidade
- Ao abrir, lê `mods/PELE/latest.json` e `mods/index.json` (e as assinaturas) deste repositório. Pacotes, P.E.L.E e versões novas do instalador vêm do GitHub. As dependências vêm do Thunderstore, só quando você pede. Esses sites veem o seu endereço IP, como em qualquer download.
- Sem telemetria, sem conta, nada do seu computador é enviado.
- Configurações, registros, backups e a música ficam em `%LOCALAPPDATA%/PELE-Installer/`.

### Desinstalar
Use **Desinstalar** no último passo para tirar o P.E.L.E. Para tirar o instalador, apague o `.exe` e a pasta `%LOCALAPPDATA%/PELE-Installer/`.

## Build

`cargo build --release` on Windows (see the workflow for the exact flags). License: MIT, see [LICENSE.txt](../../../LICENSE.txt).
