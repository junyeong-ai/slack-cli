# Slack CLI

[![CI](https://github.com/junyeong-ai/slack-cli/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/junyeong-ai/slack-cli/actions/workflows/ci.yml?query=branch%3Amain)
[![Rust](https://img.shields.io/badge/rust-1.101.0%2B-orange?style=flat-square&logo=rust)](https://www.rust-lang.org)
[![DeepWiki](https://img.shields.io/badge/DeepWiki-junyeong--ai%2Fslack--cli-blue.svg?logo=data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACwAAAAyCAYAAAAnWDnqAAAAAXNSR0IArs4c6QAAA05JREFUaEPtmUtyEzEQhtWTQyQLHNak2AB7ZnyXZMEjXMGeK/AIi+QuHrMnbChYY7MIh8g01fJoopFb0uhhEqqcbWTp06/uv1saEDv4O3n3dV60RfP947Mm9/SQc0ICFQgzfc4CYZoTPAswgSJCCUJUnAAoRHOAUOcATwbmVLWdGoH//PB8mnKqScAhsD0kYP3j/Yt5LPQe2KvcXmGvRHcDnpxfL2zOYJ1mFwrryWTz0advv1Ut4CJgf5uhDuDj5eUcAUoahrdY/56ebRWeraTjMt/00Sh3UDtjgHtQNHwcRGOC98BJEAEymycmYcWwOprTgcB6VZ5JK5TAJ+fXGLBm3FDAmn6oPPjR4rKCAoJCal2eAiQp2x0vxTPB3ALO2CRkwmDy5WohzBDwSEFKRwPbknEggCPB/imwrycgxX2NzoMCHhPkDwqYMr9tRcP5qNrMZHkVnOjRMWwLCcr8ohBVb1OMjxLwGCvjTikrsBOiA6fNyCrm8V1rP93iVPpwaE+gO0SsWmPiXB+jikdf6SizrT5qKasx5j8ABbHpFTx+vFXp9EnYQmLx02h1QTTrl6eDqxLnGjporxl3NL3agEvXdT0WmEost648sQOYAeJS9Q7bfUVoMGnjo4AZdUMQku50McDcMWcBPvr0SzbTAFDfvJqwLzgxwATnCgnp4wDl6Aa+Ax283gghmj+vj7feE2KBBRMW3FzOpLOADl0Isb5587h/U4gGvkt5v60Z1VLG8BhYjbzRwyQZemwAd6cCR5/XFWLYZRIMpX39AR0tjaGGiGzLVyhse5C9RKC6ai42ppWPKiBagOvaYk8lO7DajerabOZP46Lby5wKjw1HCRx7p9sVMOWGzb/vA1hwiWc6jm3MvQDTogQkiqIhJV0nBQBTU+3okKCFDy9WwferkHjtxib7t3xIUQtHxnIwtx4mpg26/HfwVNVDb4oI9RHmx5WGelRVlrtiw43zboCLaxv46AZeB3IlTkwouebTr1y2NjSpHz68WNFjHvupy3q8TFn3Hos2IAk4Ju5dCo8B3wP7VPr/FGaKiG+T+v+TQqIrOqMTL1VdWV1DdmcbO8KXBz6esmYWYKPwDL5b5FA1a0hwapHiom0r/cKaoqr+27/XcrS5UwSMbQAAAABJRU5ErkJggg==)](https://deepwiki.com/junyeong-ai/slack-cli)

> **[English](README.en.md)** | **한국어**

**터미널과 AI 에이전트에서 Slack을 쓰는 명령줄 도구입니다.** 메시지 전송, 대화 조회, 검색, 실시간 이벤트 수신을 브라우저 없이 처리합니다.

```mermaid
flowchart BT
    slack["Slack"]
    cli["slack-cli 명령"]
    daemon["slack-cli daemon<br/>(이벤트 로그)"]
    user["사람 · AI 에이전트"]

    slack <-->|"전송 · 조회 · 검색"| cli
    cli <-->|"명령 · JSON"| user
    slack -->|"멘션 · 스레드 답글"| daemon
    daemon -->|"events pull"| user
```

- **에이전트용 출력** — `--json`은 한 줄 JSON을 내고, 실패는 종료 코드와 오류 JSON으로 구분합니다.
- **Claude Code 스킬 포함** — 설치 스크립트가 같은 버전의 `slack-workspace` 스킬을 함께 설치합니다.
- **실시간 이벤트** — 데몬이 모아 둔 멘션과 스레드 답글을 이어서 읽습니다.
- **빠른 이름 조회** — 사용자와 채널 이름을 로컬 캐시에서 찾습니다.

[빠른 시작](#빠른-시작) · [명령어](#명령어) · [사용법](#사용법) · [인증](#인증) · [설정](#설정) · [실시간 이벤트](#실시간-이벤트) · [설치와 업데이트](#설치와-업데이트) · [문제 해결](#문제-해결)

## 빠른 시작

```bash
# 1. 설치 (macOS, Linux)
curl -fsSL https://raw.githubusercontent.com/junyeong-ai/slack-cli/main/scripts/install.sh | bash

# 2. 로그인: 둘 중 하나
slack-cli auth login --client-id <client-id>   # 브라우저로 로그인
slack-cli auth login --method static           # 가지고 있는 토큰 붙여넣기

# 3. 사용
slack-cli users "john"
slack-cli send "#general" -t "Hello!"
slack-cli search "배포 일정이 바뀐 이유는?"
```

- client ID가 없다면 [Slack 앱 준비](#slack-앱-준비)를 먼저 따라 하세요.
- Windows는 [설치와 업데이트](#설치와-업데이트)를 참고하세요.
- 이름으로 처음 조회할 때 사용자나 채널 목록을 받습니다. 큰 워크스페이스에서는 몇 분 걸립니다.

## 명령어

옵션은 `slack-cli help <명령>`으로 봅니다. 어느 명령에나 `--json`(JSON 출력), `--profile <name>`(이번만 다른 프로필), `-v`(디버그 로그)를 붙일 수 있습니다. `<ch>`에 넣는 값은 [채널 지정](#채널-지정)에 있습니다.

### 메시지

| 명령 | 하는 일 |
|---|---|
| `send <ch>` | 메시지를 보냅니다. `--thread <ts>`를 붙이면 스레드에 답장합니다 |
| `update <ch> <ts>` | 메시지를 고칩니다 |
| `delete <ch> <ts>` | 메시지를 지웁니다 |
| `schedule <ch> <at>` | 예약 전송합니다. 시각은 `2026-10-25T09:00:00+09:00` 또는 Unix 초, 최대 120일 뒤 |
| `scheduled` | 이 토큰으로 예약한 메시지를 봅니다 |
| `unschedule <ch> <id>` | 예약을 취소합니다 (게시 60초 전까지) |
| `upload <ch> <path>` | 파일을 올려 채널에 공유합니다 |
| `download <file>` | 공유된 파일을 받아 저장합니다. `--output <path>`로 위치를 정합니다 |
| `permalink <ch> <ts>` | 메시지 링크를 얻습니다 |
| `dm <user>[,<user>…]` | DM이나 그룹 DM(최대 8명)을 열고 채널 ID를 얻습니다 |

### 조회와 검색

| 명령 | 하는 일 |
|---|---|
| `messages <ch>` | 채널 메시지를 읽습니다 |
| `thread <ch> <ts>` | 스레드를 읽습니다. `<ts>`는 스레드 안의 어느 메시지든 됩니다 |
| `search <query>` | 워크스페이스 전체를 검색합니다 (user 토큰 필요) |
| `search --capabilities` | 시맨틱 검색을 쓸 수 있는지 확인합니다 |
| `users <query>` | 이름이나 이메일로 사용자를 찾습니다. ID로는 `--id U1,U2` |
| `channels <query>` | 이름으로 채널을 찾습니다. ID로는 `--id C1,C2` |
| `members <ch>` | 채널 멤버를 봅니다 |
| `emoji` | 커스텀 이모지를 봅니다. `--query`로 거릅니다 |

### 반응, 핀, 북마크

| 추가 | 제거 | 조회 |
|---|---|---|
| `react <ch> <ts> <emoji>` | `unreact <ch> <ts> <emoji>` | `reactions <ch> <ts>` |
| `pin <ch> <ts>` | `unpin <ch> <ts>` | `pins <ch>` |
| `bookmark <ch> <title> <url>` | `unbookmark <ch> <id>` | `bookmarks <ch>` |

### 이벤트

| 명령 | 하는 일 |
|---|---|
| `watch` | 규칙에 맞는 이벤트를 바로 출력합니다. 저장하지 않습니다 |
| `daemon run`, `daemon status`, `daemon stop` | 데몬을 실행하고, 상태를 보고, 종료합니다 |
| `events pull` | 아직 ack하지 않은 이벤트를 읽습니다 |
| `events ack --through <seq>` | `<seq>`까지 처리했다고 표시합니다 |
| `events stats`, `events prune`, `events path` | 로그 상태를 보고, 보존 정책을 적용하고, 위치를 봅니다 |

### 관리

| 명령 | 하는 일 |
|---|---|
| `auth login`, `auth logout` | 로그인하고, 로그아웃하며 토큰을 폐기합니다. 끝난 로그인의 이름 캐시는 지웁니다 |
| `auth status` | 토큰 만료 시각을 봅니다. `--verify`는 토큰마다 Slack에 유효한지 확인하고, 거부된 것이 있으면 `3`으로 끝납니다 |
| `auth profiles`, `auth use <name>` | 저장된 프로필을 보고, 활성 프로필을 바꿉니다 |
| `auth scopes` | Slack 앱에 등록할 scope를 봅니다 |
| `cache refresh`, `cache stats`, `cache path` | 이름 캐시를 다시 받고, 상태와 위치를 봅니다 |
| `config show`, `config edit`, `config path` | 설정을 보고, 고치고, 위치를 봅니다 |
| `self update` | 최신 릴리스로 교체합니다. `--check`는 확인만 합니다 |

## 사용법

### 채널 지정

| 넣는 값 | 가리키는 대상 |
|---|---|
| `#general`, `general` | 이름이 정확히 같은 채널 (대소문자 무시) |
| `C…`, `G…`, `D…` | 해당 ID의 대화 |
| `U…`, `W…` | 그 사용자와 이미 열려 있는 DM. 없으면 `dm`으로 먼저 엽니다 |

### 메시지 쓰기

```bash
slack-cli send "#general" -t "공지사항입니다"
slack-cli send "#general" --markdown-text "**굵게** 쓴 공지"
slack-cli send "#general" -b @blocks.json -t "모바일 알림에 보일 글"
slack-cli send "#general" --thread 1234.5678 -t "스레드 답장"
slack-cli upload "#general" ./report.pdf --comment "주간 보고"
```

| 본문 옵션 | 형식 | 알아 둘 점 |
|---|---|---|
| `-t`, `--text` | Slack mrkdwn | 약 4,000자를 넘으면 여러 메시지로 나뉠 수 있고, 40,000자에서 잘립니다 |
| `--markdown-text` | 표준 Markdown | 최대 12,000자. `-t`, `-b`와 함께 쓸 수 없습니다 |
| `-b`, `--blocks` | Block Kit JSON | 함께 준 `-t`는 모바일 알림과 스크린 리더에 쓰입니다 |
| `-a`, `--attachments` | 첨부 JSON (구형) | 새로 만들 때는 `-b`를 쓰세요 |
| `-m`, `--metadata` | `{event_type, event_payload}` JSON | 본문 옵션과 함께 쓰며, `schedule`에는 쓸 수 없습니다 |

JSON 옵션은 `@파일`, `-`(stdin, 한 번에 하나), 또는 JSON 문자열을 받습니다.

> [!WARNING]
> 프로필에 봇 토큰이 없으면 메시지는 **본인 이름으로** 나가며 봇 표시가 붙지 않습니다.

> [!NOTE]
> 글이 여러 메시지로 나뉘면 `send --json`의 `ts`는 마지막 메시지이고, `split_message_timestamps`에 전체 `ts`가 있습니다. 지우거나 고칠 때는 메시지마다 하세요.

### 메시지 읽기

```bash
slack-cli messages "#general" --oldest 2026-12-01 --latest 2026-12-08   # 12월 1일~7일
slack-cli messages "#general" --expand reactions,permalink --json
slack-cli messages "#general" --cursor <next_cursor> --json             # 다음 페이지
slack-cli thread "#general" 1234.5678 --json
```

- **페이지** — 기본 15건입니다. `--json` 출력은 `{messages, next_cursor}`이고, `next_cursor`가 `null`이 될 때까지 `--cursor`로 이어 읽습니다.
- **스레드 순서** — 최근 답글부터 페이지가 나옵니다. 모두 모은 뒤 `ts`로 정렬하세요.
- **날짜** — `YYYY-MM-DD`는 시스템 시간대의 자정이고, `--latest`로 준 시각은 포함하지 않습니다.
- **필드** — 기본 출력은 가볍습니다. 반응, 블록, 수정 여부 등은 `--expand`로 추가합니다. 텍스트 출력에는 `date`와 `user_name`만 더해집니다.
- **빈 `text`** — 파일만 올린 메시지입니다. `files`의 `id`를 `download`에 넣으면 내용을 받습니다.

### 검색

```bash
slack-cli search "배포 일정이 바뀐 이유는?"
slack-cli search "배포" --channel "#release" --after 2026-12-01
slack-cli search "장애" --modifiers "from:@alice has:pin" --sort timestamp
```

- **검색어** — 질문이나 문장으로 쓰면 뜻이 비슷한 메시지까지 찾습니다 (AI 검색을 쓸 수 있는 워크스페이스). 키워드만 나열하면 모두 들어 있는 메시지를 찾습니다.
- **스레드** — `--json` 결과의 `thread_ts`는 그 메시지가 속한 스레드입니다. 스레드에 속하지 않으면 없습니다.
- **범위** — 봇 메시지, 보관된 채널, 삭제된 사용자는 빠집니다. `--include-bots`, `--include-archived`, `--include-deleted-users`로 넣습니다.
- **대상** — 기본은 메시지입니다. `--content-types messages,files,channels,users`로 넓힙니다.
- **정렬** — `--sort timestamp`는 키워드가 일치하는 것만 찾으므로 순서뿐 아니라 결과도 달라질 수 있습니다.

`users`와 `channels`도 이름으로 찾으면 봇과 보관된 채널이 빠집니다. 정확한 ID로 찾으면 나옵니다.

### 종료 코드와 오류

| 코드 | 의미 |
|---|---|
| `0` | 성공 |
| `1` | 일반 오류 |
| `2` | 잘못된 사용법 (`--json`이어도 일반 텍스트로 출력) |
| `3` | 인증 오류 |
| `4` | 호출 한도 초과 |

`--json`에서 실패하면 stderr의 마지막 줄이 `{"error": {"code", "message"}}`입니다. Slack이 거부한 요청이면 `code`는 `channel_not_found` 같은 Slack 오류 이름입니다.

## 인증

| | 브라우저 로그인 (PKCE) | 토큰 붙여넣기 (static) |
|---|---|---|
| **알맞은 경우** | 본인 계정으로 쓸 때 | CI, 봇, 이미 토큰이 있을 때 |
| **준비물** | 앱의 client ID | `xoxp-` 또는 `xoxb-` 토큰 |
| **봇 토큰** | 받을 수 없음 | 함께 등록 가능 |
| **만료** | 12시간짜리 토큰을 자동 갱신. 30일간 쓰지 않으면 다시 로그인 | 자동 갱신하지 않음 |

```bash
slack-cli auth login --client-id <client-id>   # 브라우저
slack-cli auth login --method static           # 토큰을 물어보고, 입력은 화면에 보이지 않음
```

터미널이 아닌 곳에서는 토큰을 `--user-token`, `--bot-token`으로 넘기거나, `--method pkce`로 출력된 URL을 직접 여세요.

### Slack 앱 준비

1. [api.slack.com/apps](https://api.slack.com/apps)에서 앱을 만듭니다.
2. **OAuth & Permissions**의 User Token Scopes에 아래 scope를 추가합니다.
3. 같은 화면의 Redirect URLs에 `http://127.0.0.1:53682/callback`을 등록합니다. 포트는 `--port`로 바꿀 수 있습니다.
4. 같은 화면에서 PKCE를 켜고, **Basic Information**에서 client ID를 복사합니다.

> [!WARNING]
> PKCE는 한 번 켜면 Slack 지원팀에 문의하지 않고는 끌 수 없습니다.

<details>
<summary><b>User Token Scopes</b></summary>

<!-- scopes:user -->
```
bookmarks:read  bookmarks:write  channels:history  channels:read
chat:write  emoji:read  files:read  files:write
groups:history  groups:read  im:history  im:read
im:write  mpim:history  mpim:read  mpim:write
pins:read  pins:write  reactions:read  reactions:write
search:read.files  search:read.im  search:read.mpim  search:read.private
search:read.public  search:read.users  users:read  users:read.email
```
<!-- /scopes:user -->

</details>

<details>
<summary><b>Bot Token Scopes</b> (봇 토큰을 함께 쓸 때)</summary>

<!-- scopes:bot -->
```
bookmarks:read  bookmarks:write  channels:history  channels:read
chat:write  emoji:read  files:read  files:write
groups:history  groups:read  im:history  im:read
im:write  metadata.message:read  mpim:history  mpim:read
mpim:write  pins:read  pins:write  reactions:read
reactions:write  search:read.public  users:read  users:read.email
```
<!-- /scopes:bot -->

</details>

허용되지 않는 scope가 있으면 [설정](#설정)의 `exclude_scopes`에 적으세요. 그 scope가 필요한 명령만 쓸 수 없게 됩니다.

### 어떤 토큰이 쓰이나

여러 개가 설정돼 있으면 위에 있는 것을 씁니다.

1. 환경 변수 `SLACK_USER_TOKEN`, `SLACK_BOT_TOKEN`
2. `--profile`이나 `SLACK_PROFILE`로 지정한 프로필
3. 활성 프로필 (`auth use`로 바꿈)

프로필에 토큰이 둘 다 있으면 쓰기 명령은 봇 토큰을, 검색은 user 토큰을 씁니다. 토큰은 `auth.json`에만 저장되며, 캐시와 이벤트는 프로필마다 분리됩니다.

## 설정

파일 위치는 `slack-cli config path`로 확인하고 `slack-cli config edit`로 고칩니다. 파일이 없어도 기본값으로 동작합니다.

| 설정 | 바꿀 때 |
|---|---|
| `[auth] client_id` | 로그인할 때마다 `--client-id`를 붙이고 싶지 않을 때 |
| `[auth] exclude_scopes` | 앱이나 워크스페이스가 허용하지 않는 scope가 있을 때. 하나라도 섞이면 로그인 전체가 거부됩니다 |
| `[cache] channel_types` | DM이나 그룹 DM도 이름 캐시에 넣을 때 |
| `[output] *_fields` | 기본으로 출력할 필드를 바꿀 때 |
| `[connection] app_distribution` | Marketplace 밖에서 다른 워크스페이스에 배포한 앱일 때 `commercial_external`. Slack이 호출당 15건, 분당 1회로 제한합니다 |
| `[connection] timeout_seconds` | 큰 파일을 올리거나 받을 때 |
| `[events]` | [실시간 이벤트](#실시간-이벤트)를 쓸 때 |

<details>
<summary><b>전체 설정과 기본값</b></summary>

```toml
[auth]
client_id = "1234.5678"          # 기본값 없음
exclude_scopes = []

[cache]
ttl_users_hours = 168
ttl_channels_hours = 168
refresh_threshold_percent = 10   # TTL의 10%가 지나면 오래됐다고 알림
channel_types = ["public_channel", "private_channel"]   # + mpim, im
# data_path = "~/other/place"    # 기본: 설정 디렉터리의 cache/

[output]                         # 허용 값은 각 명령의 --expand와 같음
users_fields    = ["id", "name", "real_name", "email"]
channels_fields = ["id", "name", "type", "members"]
messages_fields = ["ts", "user", "bot_id", "username", "text", "thread_ts", "reply_count", "subtype", "files", "metadata"]

[connection]
api_base_url = "https://slack.com/api"
rate_limit_per_minute = 20
app_distribution = "marketplace_or_internal"   # 또는 commercial_external
timeout_seconds = 30

[retry]                          # 호출 한도(429)에 걸렸을 때. Retry-After가 있으면 그 값을 따름
max_attempts = 3                 # 첫 요청 포함
initial_delay_ms = 1000
max_delay_ms = 60000
exponential_base = 2.0

[events]
mode = "spool"                   # stream | spool | archive
store_body = false               # true면 본문도 저장
store_raw = false                # true면 Slack 원본 payload도 실음 (규칙을 만들 때 사용)
retention_days = 7
max_bytes = 268435456            # 로그 크기 상한 (256MiB)
buffer = 1024                    # 처리 대기 큐 크기
on_overflow = "drop_oldest"      # 또는 drop_newest
backfill = true                  # 재연결할 때 놓친 메시지 복구
backfill_max_channels = 20
backfill_max_age_hours = 24
# data_path = "~/other/place"    # 기본: 설정 디렉터리의 events/

[[events.sink]]                  # 없으면 stdout 하나
name = "agent"
type = "stdout"                  # stdout | exec | http
# command = ["my-agent"]         # exec: 이벤트마다 실행하고 JSON을 stdin으로 전달
# url = "http://127.0.0.1:8080"  # http: JSON을 POST
timeout_seconds = 30

[[events.rule]]                  # 없으면 나를 멘션한 메시지만
name = "mention"
on = ["message"]
mentions_me = true

[[events.rule]]
name = "watched-thread"
on = ["message", "reaction_added", "reaction_removed"]
subscribe_emoji = "eyes"
```

</details>

### 환경 변수

작업 디렉터리나 가장 가까운 상위 디렉터리의 `.env`에서도 읽습니다.

| 변수 | 용도 |
|---|---|
| `SLACK_USER_TOKEN` | 저장된 프로필 대신 쓸 user 토큰 |
| `SLACK_BOT_TOKEN` | 저장된 프로필 대신 쓸 봇 토큰 |
| `SLACK_APP_TOKEN` | 실시간 이벤트용 app-level 토큰 |
| `SLACK_PROFILE` | 사용할 프로필 (`--profile`이 우선) |
| `SLACK_CLI_CLIENT_ID` | 브라우저 로그인용 client ID (`--client-id`가 우선) |
| `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY`, `NO_PROXY` | 프록시. 실시간 이벤트는 `http://` 프록시만 지원합니다 |
| `SSL_CERT_FILE`, `SSL_CERT_DIR` | (Linux) 시스템 인증서 대신 신뢰할 CA 인증서 |
| `RUST_LOG` | 로그 필터 (예: `debug`). `--verbose`보다 우선 |
| `NO_COLOR` | 로그 색 끄기 |
| `EDITOR` | `config edit`이 여는 편집기 |

## 실시간 이벤트

Socket Mode 데몬이 Slack의 이벤트를 받아 규칙에 맞는 것만 남깁니다.

```mermaid
flowchart TB
    slack["Slack"] -->|"Socket Mode"| daemon["slack-cli daemon<br/>규칙에 맞는 이벤트만 남김"]
    daemon --> log[("이벤트 로그")]
    daemon --> sink["싱크"]
    log -->|"pull: events pull"| agent["에이전트"]
    sink -->|"push: exec · http"| agent
```

### 시작하기

1. Slack 앱에서 **Socket Mode**를 켭니다.
2. **Basic Information → App-Level Tokens**에서 `connections:write` scope로 토큰을 만듭니다.
3. **Event Subscriptions → Subscribe to events on behalf of users**에 `message.channels`, `message.groups`, `message.im`, `message.mpim`, `reaction_added`, `reaction_removed`를 추가합니다. 봇 이벤트가 아니므로 채널마다 봇을 초대할 필요가 없습니다.
4. 토큰을 등록하고 실행합니다.

```bash
slack-cli auth login --app-token xapp-...   # 지금 쓰는 프로필에 추가
slack-cli watch                             # 바로 보기
slack-cli daemon run                        # launchd나 systemd로 계속 실행
```

`watch`와 `daemon run`은 같은 프로필에서 동시에 실행할 수 없습니다. 12시간마다 바뀌는 `xoxe.xapp-` 토큰은 저장하거나 갱신하지 않으므로, 직접 갱신해 `SLACK_APP_TOKEN`으로 넘기고 데몬을 다시 시작하세요.

### 받는 방법 고르기

둘 중 **하나만** 쓰세요. 함께 쓰면 같은 이벤트를 두 번 받습니다.

| | pull (권장) | push |
|---|---|---|
| **받는 방법** | `events pull`로 읽고 `events ack`로 표시 | `exec` 또는 `http` 싱크가 즉시 호출 |
| **에이전트가 꺼져 있었다면** | 보존 기간 안이면 이어서 읽음 | 그동안의 이벤트를 잃음 |
| **실패하면** | ack하지 않은 이벤트를 다시 읽음 | 재시도하지 않음 |
| **필요한 설정** | `mode`가 `spool` 또는 `archive` | `[[events.sink]]` |

### 에이전트에 연결하기

```mermaid
sequenceDiagram
    participant A as 에이전트
    participant C as slack-cli
    A->>C: events pull --consumer agent --json
    C-->>A: 이벤트 (seq 41, 42)
    A->>C: send (41에 답장)
    A->>C: events ack --through 41
    Note over A,C: ack 전에 멈추면 41을 다시 받습니다
```

같은 이벤트를 다시 받을 수 있으므로, 처리한 이벤트 `id`를 기록해 두면 중복 답장을 막을 수 있습니다. 소비자 이름(`--consumer`)은 늘 같은 것을 쓰세요. 새 이름은 남아 있는 이벤트를 처음부터 읽습니다.

<details>
<summary><b>예제: 사람이 쓴 메시지에 스레드로 답장하기</b></summary>

```bash
set -euo pipefail
# 일반 메시지, 파일 첨부, 채널에도 보낸 답글, /me 메시지만 고릅니다.
written='.kind == "message" and ((.subtype // "") | IN("", "file_share", "thread_broadcast", "me_message"))'
batch=$(slack-cli events pull --consumer agent --limit 20 --json)
while IFS= read -r event; do
    [ -n "$event" ] || continue
    seq=$(jq -er '.seq' <<<"$event")
    if jq -e "$written" <<<"$event" >/dev/null; then
        ts=$(jq -er '.thread_ts // .ts' <<<"$event")
        ch=$(jq -er '.channel' <<<"$event")
        id=$(jq -er '.id' <<<"$event")
        reply=$(my-agent "$event")
        metadata=$(jq -cn --arg id "$id" \
            '{event_type:"assistant_reply",event_payload:{source_event:$id}}')
        slack-cli send "$ch" --thread "$ts" -t "$reply" -m "$metadata"
    fi
    slack-cli events ack --consumer agent --through "$seq"
done <<<"$batch"
```

</details>

> [!WARNING]
> 자동 답장은 봇 토큰으로 보내세요. user 토큰으로 보내면 본인이 직접 쓴 것처럼 보입니다.

### 보존 방식

| `mode` | 로그에 남는 기간 |
|---|---|
| `spool` | 모든 소비자가 ack할 때까지 (기본값) |
| `archive` | `retention_days` 동안 |
| `stream` | 남기지 않음. `events pull`을 쓸 수 없음 |

`spool`과 `archive` 모두 `retention_days`(7일)와 `max_bytes`(256MiB)를 넘으면 지워집니다. 기본 설정(`store_body = false`)은 채널, `ts`, 작성자 같은 참조만 저장하므로, 본문은 `slack-cli thread`로 읽거나 `store_body = true`로 바꾸세요.

### 규칙

| 조건 | 맞는 이벤트 |
|---|---|
| `mentions_me` | 나를 멘션한 메시지 |
| `keywords` | 낱말이 들어간 메시지 (대소문자 무시) |
| `from_users` | 지정한 사용자의 메시지 |
| `subscribe_emoji` | 내가 이 이모지를 붙인 스레드의 이후 답글. 떼면 멈춥니다 |
| `channels` | 위 조건을 적용할 대화 ID. 이름은 쓸 수 없습니다 |

`channels`로 범위를 좁히고, 나머지 조건은 하나만 맞아도 됩니다. 내가 쓴 메시지는 `include_own_messages = true`일 때만 포함됩니다. `subscribe_emoji`를 쓰는 규칙은 `on`에 `message`, `reaction_added`, `reaction_removed`를 모두 적으세요.

### 알아 둘 한계

| 상황 | 결과 | 대처 |
|---|---|---|
| 데몬 둘이 같은 Slack 앱을 씀 | Slack이 이벤트를 **나눠 보내** 각자 일부만 받음 | 데몬마다 앱을 따로 만드세요 |
| 연결이 끊김 | 채널 메시지와 구독한 스레드 답글은 최근 24시간, 최대 20개 채널까지 복구. 반응, 수정, 삭제는 잃음 | `backfill_*` 설정으로 범위를 조정하세요 |
| 싱크가 느림 | 큐(`buffer`)가 차면 이벤트를 버림 | `daemon status`로 확인하고 pull을 쓰세요 |
| 싱크가 stdout에 쓰지 못함 | 데몬이 stdout 출력을 멈춤 | 데몬을 다시 시작하고, 밀린 이벤트는 `events pull`로 읽으세요 |
| 답글에 구독 이모지를 붙임 | 그 스레드가 구독되지 않음 | 스레드의 첫 메시지에 붙이세요 |

## 설치와 업데이트

| 환경 | 방법 |
|---|---|
| macOS, Linux | 아래 설치 스크립트를 실행합니다. curl과 Perl이 필요합니다 |
| Windows | [최신 zip](https://github.com/junyeong-ai/slack-cli/releases/latest/download/slack-cli-x86_64-pc-windows-msvc.zip)을 받아 `slack-cli.exe`를 PATH에 둡니다 |
| 소스 빌드 | Rust 1.101.0 이상에서 아래 `cargo install`을 실행합니다 |

```bash
# 설치. 다시 실행하면 CLI와 스킬을 모두 최신으로 올립니다
curl -fsSL https://raw.githubusercontent.com/junyeong-ai/slack-cli/main/scripts/install.sh | bash

# 버전이나 위치 지정 (기본 위치: ~/.local/bin)
curl -fsSL https://raw.githubusercontent.com/junyeong-ai/slack-cli/main/scripts/install.sh |
    SLACK_CLI_VERSION=v0.23.1 INSTALL_DIR="$HOME/bin" bash

# CLI만 업데이트
slack-cli self update

# 소스에서 빌드
cargo install --locked --git https://github.com/junyeong-ai/slack-cli
```

- **검증** — 내려받은 파일의 SHA-256을 항상 확인하고, `cosign`이 있으면 서명도 확인합니다.
- **스킬** — `~/.claude/skills/slack-workspace`에 설치합니다. 기존 스킬은 설정 디렉터리의 `skill-backups/`에 보관합니다.

### 제거

```bash
# CLI만 제거
curl -fsSL https://raw.githubusercontent.com/junyeong-ai/slack-cli/main/scripts/uninstall.sh | bash

# 스킬과 설정까지 모두 제거
curl -fsSL https://raw.githubusercontent.com/junyeong-ai/slack-cli/main/scripts/uninstall.sh |
    bash -s -- --yes
```

> [!CAUTION]
> `--yes`는 모든 로그인, 캐시, 스킬 백업, 아직 읽지 않은 이벤트를 지웁니다. 읽지 않은 이벤트는 Slack에서 다시 받을 수 없습니다.

## 문제 해결

| 증상 | 해결 |
|---|---|
| 새로 생긴 채널이나 사용자를 찾지 못함 | `slack-cli cache refresh`를 실행하세요 |
| 오류에 `missing_scope`가 나옴 | 앱에 scope를 추가하고 `slack-cli auth login`을 다시 실행하세요 |
| 로그인이 만료됨 | `slack-cli auth login`을 다시 실행하세요 |
| 지정한 `--profile`이 적용되지 않음 | `SLACK_USER_TOKEN`과 `SLACK_BOT_TOKEN`을 해제하세요. `.env`도 확인하세요 |
| 원인을 모르겠음 | `-v`를 붙여 디버그 로그를 보세요 |

## 지원

- [GitHub Issues](https://github.com/junyeong-ai/slack-cli/issues)
- [변경 이력](CHANGELOG.md)
- [개발자 가이드](CLAUDE.md)
