# API local (desktop ↔ celular)

Contrato completo: [`packages/api-contracts/openapi.yaml`](../packages/api-contracts/openapi.yaml) (OpenAPI 3.1).

## Fluxo
1. Usuário ativa o serviço (porta padrão 47831, todas as interfaces locais) e gera o QR Code.
2. QR: `{"v":1,"app":"cryptominer-hub","name","hosts":[IPs privados],"port","fp":<SHA-256 do certificado>,"code":<uso único>,"short":<6 dígitos>}`.
3. Celular: `POST /api/devices/pair {code, device_name, device_model}` → aguarda o usuário clicar **Autorizar** (até 120 s) → `{device_id, device_token, fingerprint}`.
4. `POST /api/auth/session {device_id, device_token}` → `{access_token, expires_in: 3600}`.
5. Requisições com `Authorization: Bearer <access_token>`; WebSocket `wss://host:port/api/ws`.

## Endpoints
| Método | Caminho | Função |
|---|---|---|
| GET | /api/health | identificação (sem autenticação) |
| POST | /api/devices/pair | pareamento |
| POST | /api/auth/session | token de sessão |
| GET | /api/status | estado completo + estimativa rotulada |
| GET | /api/hardware | relatório de hardware |
| GET | /api/mining/statistics | estatísticas, sistema, proteção térmica |
| GET | /api/mining/history?days=7 | histórico (1–90 dias) |
| GET | /api/wallets | carteiras (endereços mascarados) |
| GET | /api/pools | pools |
| GET | /api/settings | configurações (leitura) |
| GET | /api/devices | aparelhos pareados |
| DELETE | /api/devices/{id} | desfazer o pareamento do próprio aparelho |
| POST | /api/mining/start · pause · resume · stop · restart | controles |
| POST | /api/mining/profile | trocar perfil |
| GET | /api/ws | WebSocket (`status`, `snapshot`, `event`) |

## Segurança
TLS 1.2/1.3 (rustls) com certificado autoassinado P-256 e pinning; código de pareamento de uso único (5 min, 5 tentativas);
confirmação humana; tokens guardados só como SHA-256; comparação em tempo constante; sessões de 1 h;
revogação imediata (REST e WebSocket); 10 falhas por IP em 10 min → 429; sem UPnP.

## Implementações
- Servidor: `crates/communication` (axum + axum-server + rustls/ring).
- Cliente Android: `apps/android/.../network/HubApi.kt` (OkHttp + `PinnedTrustManager`).
- Teste de interoperabilidade: `crates/communication/examples/interop_server.rs` + `InteropTest.kt`.
