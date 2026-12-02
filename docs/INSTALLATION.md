# Instalação e compilação

## Para usuários
| Sistema | Arquivo | Como instalar |
|---|---|---|
| Windows 10/11 64 bits | `CRYPTOMINER-HUB-WINDOWS-x64-SETUP.exe` | Dois cliques → Avançar → Concluir (instala para o usuário atual, sem precisar de administrador). Cria atalho no menu Iniciar e desinstalador. |
| Windows (empresas) | `CRYPTOMINER-HUB-WINDOWS-x64.msi` | Dois cliques ou `msiexec /i arquivo.msi` |
| Linux (Ubuntu e derivados) | `.AppImage` / `.deb` | Gerados pelo CI (`.github/workflows/build.yml`) ou por `scripts/build-linux.sh` em uma máquina Linux. |
| Android 10+ | `CRYPTOMINER-HUB-ANDROID.apk` | Veja [ANDROID_GUIDE.md](ANDROID_GUIDE.md). |

O aplicativo **não** inicia mineração após a instalação e **não** se configura para abrir com o sistema.
O minerador XMRig é baixado só quando você clica em **Instalar** (tela Mineração ou assistente).

Pasta de dados: Windows `%APPDATA%\com.cryptominerhub.desktop`; Linux `~/.local/share/com.cryptominerhub.desktop`.
A desinstalação mantém essa pasta (histórico e carteiras). Apague-a manualmente se quiser remover tudo.

## Compilação (desenvolvedores)

### Ferramentas usadas na versão 1.0.0
| Ferramenta | Versão validada |
|---|---|
| Rust (MSVC) | 1.100.1 |
| Node.js | 25.4 |
| Visual Studio Build Tools 2022 (C++) | — |
| JDK | 17.0.19 |
| Gradle (wrapper) | 9.5.0 |
| Android Gradle Plugin / Kotlin | 9.3.1 / 2.4.20 |
| Android SDK | platform 37.1 (compileSdk), build-tools 36/37 |

### Comandos
```powershell
./scripts/test.ps1            # testes (Rust, interface, Android + interoperabilidade)
./scripts/test.ps1 -Real      # + download/verificação/benchmark do XMRig oficial
./scripts/build-windows.ps1   # target/release/bundle/{nsis,msi}
./scripts/build-android.ps1   # APK debug, APK release assinado, AAB
./scripts/package.ps1         # releases/ com nomes finais, PDFs, ZIP do código e SHA-256
```
Linux: `bash scripts/build-linux.sh` (dependências listadas no script).

### Assinatura
- **Android:** chave em `~/.cryptominerhub/release.jks` + `keystore.properties` (fora do repositório). Faça backup. Para a Google Play, use o AAB e a assinatura de app da Play Console (conta do publicador).
- **Windows:** os instaladores não têm assinatura Authenticode. Para distribuir sem alerta do SmartScreen, assine com um certificado de assinatura de código do publicador (`signtool`) — não incluído.
- **Atualização automática do aplicativo:** o plugin de atualização do Tauri exige um servidor de releases e um par de chaves do publicador; não foram criados. O minerador tem atualização própria, verificada.
