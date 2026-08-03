# Stillroom

Google 계정으로만 로그인하는 Tauri 데스크톱 앱의 기본 구현입니다. 프론트엔드는 React 19, TypeScript, Tailwind CSS와 shadcn/ui 스타일 프리미티브를 사용하고, 네이티브 인증 처리는 Rust와 Tauri 2로 구현했습니다.

이 프로젝트는 `../agentic-workspace`의 pnpm/Cargo 워크스페이스 구성, Feature-Sliced Design, 헥사고날 아키텍처를 단일 앱 규모에 맞게 적용합니다.

## 핵심 기능

- Google OAuth 2.0 단일 provider 로그인
- 시스템 기본 브라우저를 이용한 인증
- Authorization Code + PKCE `S256`
- `127.0.0.1` 임의 포트를 사용하는 loopback callback
- OAuth `state` 검증을 통한 로그인 CSRF 방지
- 앱 시작 시 기존 Google 세션 복원
- 운영체제 보안 저장소를 이용한 refresh token 보관
- Google 연결 해제를 포함한 로그아웃
- 미설정, 로그인 전, 로그인 완료 상태를 구분하는 데스크톱 UI

## 로그인 방식

Google은 macOS, Windows, Linux 데스크톱 앱에서 시스템 브라우저와 loopback IP redirect를 사용하는 방식을 권장합니다. Stillroom은 Google 로그인 화면을 Tauri WebView 내부에 표시하지 않고 사용자가 신뢰하는 기본 브라우저에서 엽니다.

```mermaid
sequenceDiagram
    actor User as 사용자
    participant UI as React UI
    participant Auth as GoogleAuthService
    participant Callback as 127.0.0.1 임시 서버
    participant Browser as 시스템 브라우저
    participant Google as Google OAuth
    participant Keychain as OS 보안 저장소

    User->>UI: Google로 계속하기
    UI->>Auth: sign_in_with_google
    Auth->>Callback: 임의 포트에서 listen
    Auth->>Auth: PKCE verifier/challenge 및 state 생성
    Auth->>Browser: Google 인증 URL 열기
    Browser->>Google: 계정 로그인 및 권한 동의
    Google-->>Callback: authorization code + state
    Callback-->>Browser: Stillroom으로 돌아가기 안내
    Auth->>Auth: state 일치 여부 검증
    Auth->>Google: code + verifier + client credential 교환
    Google-->>Auth: access token + refresh token
    Auth->>Google: OpenID userinfo 조회
    Google-->>Auth: 사용자 프로필
    Auth->>Keychain: refresh token 저장
    Auth-->>UI: signed_in + 프로필
    UI-->>User: 로그인 완료 화면
```

### 로그인 단계 상세

1. React UI가 Tauri command `sign_in_with_google`을 호출합니다.
2. Rust의 `GoogleAuthService`가 동시에 여러 로그인 작업이 시작되지 않도록 인증 작업을 직렬화합니다.
3. 앱은 `127.0.0.1`의 운영체제가 선택한 임의 포트에 일회성 HTTP 서버를 엽니다.
4. 로그인마다 새로운 PKCE verifier, `S256` challenge, OAuth `state`를 생성합니다.
5. 다음 값으로 Google authorization URL을 구성합니다.
   - scope: `openid email profile`
   - `access_type=offline`
   - `prompt=consent`
   - `response_type=code`
   - 동적 loopback redirect URI
6. Tauri opener가 인증 URL을 사용자의 시스템 기본 브라우저에서 엽니다.
7. 사용자가 로그인과 동의를 마치면 Google이 authorization code와 `state`를 loopback 서버로 전달합니다.
8. 앱은 반환된 `state`가 로그인 시작 시 생성한 값과 정확히 일치하는지 검사합니다.
9. 앱은 authorization code, PKCE verifier, client ID와 client secret을 Google token endpoint의 form body로 전송합니다.
10. 발급된 access token으로 OpenID Connect userinfo endpoint를 호출해 `sub`, 이메일, 이메일 확인 여부, 이름과 프로필 사진을 가져옵니다.
11. access token은 Rust 프로세스 메모리에만 두고 refresh token은 운영체제 보안 저장소에 저장합니다.
12. 브라우저에는 앱으로 돌아가도 된다는 완료 페이지를 표시하고, 앱에는 로그인된 사용자 프로필을 표시합니다.

콜백은 3분 동안만 기다립니다. 사용자가 동의를 거절하거나 제한 시간을 넘기거나 `state` 검증에 실패하면 token 교환을 진행하지 않습니다.

## 세션 복원과 로그아웃

앱이 시작되면 프론트엔드는 `get_auth_state`를 호출합니다. 메모리에 세션이 없으면 운영체제 보안 저장소에서 refresh token을 가져와 새 access token을 발급받고 사용자 프로필을 다시 조회합니다.

```mermaid
stateDiagram-v2
    [*] --> NotConfigured: OAuth credential 없음
    [*] --> Restoring: OAuth credential 있음
    Restoring --> SignedOut: 저장된 refresh token 없음
    Restoring --> SignedIn: refresh 및 userinfo 성공
    Restoring --> SignedOut: refresh token 거부 후 credential 삭제
    SignedOut --> SigningIn: Google 로그인 시작
    SigningIn --> SignedIn: code 교환 및 userinfo 성공
    SigningIn --> SignedOut: 취소, 시간 만료 또는 검증 실패
    SignedIn --> SignedOut: 로그아웃
```

로그아웃은 다음 순서로 진행됩니다.

1. 메모리의 access token을 제거합니다.
2. 운영체제 보안 저장소의 refresh token을 제거합니다.
3. Google revoke endpoint 호출을 시도합니다.
4. 네트워크가 끊겨 revoke가 실패하더라도 로컬 로그아웃 상태는 유지합니다.

## 토큰과 credential 보관

| 데이터 | 저장 위치 | 프론트엔드 전달 | 수명 |
|---|---|---:|---|
| Google client ID | `.env`에서 Rust 바이너리에 빌드 시 포함 | 아니요 | 빌드 단위 |
| Google client secret | `.env`에서 Rust 바이너리에 빌드 시 포함 | 아니요 | 빌드 단위 |
| PKCE verifier | Rust 메모리 | 아니요 | 로그인 1회 |
| OAuth state | Rust 메모리 | 아니요 | 로그인 1회 |
| Authorization code | Rust 메모리 | 아니요 | token 교환까지 |
| Access token | Rust 메모리 | 아니요 | 앱 실행 세션 또는 만료까지 |
| Refresh token | OS 보안 저장소 | 아니요 | 로그아웃 또는 Google에서 폐기할 때까지 |
| 사용자 프로필 | Rust에서 React로 반환 | 예 | 앱 실행 세션 |

운영체제별 refresh token 저장소는 다음과 같습니다.

| 운영체제 | 저장소 |
|---|---|
| macOS | Keychain |
| Windows | Credential Manager |
| Linux | Secret Service |

Desktop 앱 바이너리는 사용자 기기에 배포되므로 포함된 client secret을 완전한 비밀 또는 보안 경계로 간주할 수 없습니다. 실질적인 authorization code 보호는 PKCE가 담당하고, 요청 위조 방지는 OAuth `state` 검증이 담당합니다.

## Google Cloud 설정

### 1. Google Auth Platform 구성

1. [Google Cloud Console의 OAuth Clients](https://console.cloud.google.com/auth/clients)로 이동합니다.
2. 프로젝트를 만들거나 기존 프로젝트를 선택합니다.
3. Google Auth Platform에서 앱 이름, 지원 이메일과 대상 사용자를 설정합니다.
4. 앱이 Testing 상태라면 로그인에 사용할 계정을 Test users에 추가합니다.
5. 데이터 액세스 scope는 `openid`, `email`, `profile`만 사용합니다.

### 2. Desktop OAuth client 생성

1. **Create client**를 선택합니다.
2. Application type을 반드시 **Desktop app**으로 선택합니다.
3. client ID와 client secret을 확인합니다.

Desktop app client는 동적 loopback 포트를 지원하므로 `http://127.0.0.1:{port}` 값을 고정 redirect URI로 등록하거나 환경변수로 관리하지 않습니다.

### 3. 프로젝트 환경 파일 작성

```sh
cp .env.example .env
```

프로젝트 루트의 `.env`에 같은 Desktop credential에서 발급된 두 값을 입력합니다.

```dotenv
GOOGLE_OAUTH_CLIENT_ID=000000000000-example.apps.googleusercontent.com
GOOGLE_OAUTH_CLIENT_SECRET=GOCSPX-example-client-secret
```

`.env`는 `.gitignore`에 포함되어 저장소에 커밋되지 않습니다. `src-tauri/build.rs`가 이 파일을 읽고 Rust 빌드 환경에 값을 전달합니다. 값은 Vite 환경변수나 JavaScript bundle로 전달되지 않습니다.

## 실행 방법

### 사전 요구사항

- Node.js 20 이상
- Corepack과 pnpm 9
- Rust 1.89 이상
- [Tauri의 운영체제별 필수 구성요소](https://v2.tauri.app/start/prerequisites/)

### 의존성 설치

```sh
corepack pnpm install
```

### 데스크톱 개발 모드

```sh
pnpm tauri:dev
```

Rust 또는 React 코드가 변경되면 개발 앱이 자동으로 다시 빌드됩니다. `.env`를 변경한 경우 실행 중인 개발 프로세스를 종료하고 위 명령으로 다시 시작하는 것이 가장 확실합니다.

### 프론트엔드만 실행

```sh
pnpm dev
```

이 모드에서는 화면을 확인할 수 있지만 Tauri command와 운영체제 보안 저장소가 없으므로 실제 Google 로그인은 동작하지 않습니다.

### 배포 번들 생성

```sh
pnpm tauri:build
```

macOS에서는 `target/release/bundle/macos`와 `target/release/bundle/dmg` 아래에 앱과 DMG가 생성됩니다. 다른 운영체제에서는 Tauri가 해당 플랫폼의 설치 패키지를 생성합니다.

## 개발 명령어

| 명령어 | 용도 |
|---|---|
| `pnpm dev` | Vite 프론트엔드 개발 서버 |
| `pnpm check-types` | TypeScript 타입 검사 |
| `pnpm test` | 프론트엔드 단위 테스트 |
| `pnpm build` | 프론트엔드 프로덕션 빌드 |
| `cargo test --workspace` | Rust application 및 OAuth 회귀 테스트 |
| `cargo clippy --workspace --all-targets -- -D warnings` | Rust 정적 검사 |
| `pnpm tauri:dev` | Tauri 데스크톱 개발 앱 |
| `pnpm tauri:build` | 데스크톱 배포 번들 생성 |

## 아키텍처

```mermaid
flowchart LR
    subgraph Frontend[React · Feature-Sliced Design]
        Page[pages/home]
        Feature[features/auth]
        Entity[entities/auth]
        UI[components/ui]
        Page --> Feature
        Feature --> Entity
        Page --> UI
    end

    subgraph Backend[Rust · Hexagonal Architecture]
        Inbound[inbound Tauri commands]
        Application[application GoogleAuthService]
        Ports[ports]
        GoogleAdapter[infrastructure Google OAuth]
        BrowserAdapter[infrastructure Tauri browser]
        StoreAdapter[infrastructure OS credential store]
        Inbound --> Application
        Application --> Ports
        Ports --> GoogleAdapter
        Ports --> BrowserAdapter
        Ports --> StoreAdapter
    end

    Entity -->|invoke| Inbound
    GoogleAdapter --> Google[Google OAuth endpoints]
    BrowserAdapter --> SystemBrowser[시스템 브라우저]
    StoreAdapter --> SecureStore[OS 보안 저장소]
```

| 경로 | 책임 |
|---|---|
| `apps/google-oauth-desktop/src/app` | 앱 조립과 전역 스타일 |
| `apps/google-oauth-desktop/src/pages` | 화면 단위 UI |
| `apps/google-oauth-desktop/src/features/auth` | 인증 상태와 사용자 상호작용 |
| `apps/google-oauth-desktop/src/entities/auth` | 인증 타입과 Tauri invoke 어댑터 |
| `apps/google-oauth-desktop/src/components/ui` | shadcn/ui 스타일 프리미티브 |
| `apps/google-oauth-desktop/src-tauri/src/domain` | 순수 인증 도메인 모델 |
| `apps/google-oauth-desktop/src-tauri/src/ports` | OAuth, 브라우저, credential 저장 인터페이스 |
| `apps/google-oauth-desktop/src-tauri/src/application` | 세션 복원, 로그인, 로그아웃 유스케이스 |
| `apps/google-oauth-desktop/src-tauri/src/infrastructure` | Google OAuth, Tauri opener, OS 보안 저장소 어댑터 |
| `apps/google-oauth-desktop/src-tauri/src/inbound` | 얇은 Tauri command 어댑터 |

프론트엔드가 사용하는 인증 인터페이스는 세 가지입니다.

| Tauri command | 결과 |
|---|---|
| `get_auth_state` | 설정 누락, 로그아웃 또는 로그인 프로필 상태 반환 |
| `sign_in_with_google` | 시스템 브라우저 로그인을 시작하고 완료된 프로필 반환 |
| `sign_out` | 로컬 credential 제거 후 로그아웃 상태 반환 |

Google만 지원하므로 범용 provider registry나 provider 선택 모델은 만들지 않았습니다. OAuth, 브라우저, credential 저장처럼 실제 구현이 달라지는 seam만 port로 분리하고 테스트 fake를 제공합니다.

## 보안 설계

- callback 서버는 `127.0.0.1`에만 bind하며 LAN 인터페이스에 노출하지 않습니다.
- 로그인마다 임의 포트, 새로운 PKCE verifier와 새로운 `state`를 사용합니다.
- PKCE challenge는 `S256` 방식으로 생성합니다.
- callback 제한 시간은 3분입니다.
- token과 userinfo 요청은 Rust에서 직접 수행합니다.
- OAuth HTTP client는 redirect follow를 비활성화합니다.
- 앱은 최소 scope인 `openid email profile`만 요청합니다.
- access token과 refresh token을 React 상태나 브라우저 저장소에 넣지 않습니다.
- 로그아웃 시 로컬 credential을 먼저 삭제한 뒤 원격 revoke를 시도합니다.

## 문제 해결

### OAuth 설정 필요 화면이 표시됨

`.env`에 다음 두 항목이 모두 있으며 빈 값이 아닌지 확인한 후 `pnpm tauri:dev`를 다시 실행합니다.

- `GOOGLE_OAUTH_CLIENT_ID`
- `GOOGLE_OAUTH_CLIENT_SECRET`

### `client_secret is missing`

앱이 이전 빌드를 실행 중이거나 `.env`에 client secret이 없습니다. 최신 코드는 token 및 refresh 요청의 form body에 client secret을 포함합니다. 앱을 완전히 종료한 뒤 `pnpm tauri:dev`로 다시 빌드합니다.

### `invalid_client`

client ID와 client secret이 서로 다른 OAuth credential에서 복사되었을 가능성이 큽니다. Google Cloud Console에서 같은 Desktop app 항목의 값인지 확인합니다.

### `redirect_uri_mismatch`

OAuth client 유형이 Web application일 가능성이 큽니다. Application type이 Desktop app인지 확인합니다. 이 앱은 `127.0.0.1`의 동적 loopback 포트를 사용합니다.

### `access_denied`

사용자가 동의를 취소했거나 Testing 상태의 OAuth 앱에 현재 계정이 Test user로 등록되지 않았을 수 있습니다.

### 로그인 완료 후 앱으로 돌아오지 않음

방화벽이나 보안 프로그램이 loopback 연결을 막는지 확인합니다. 앱은 외부 인터페이스가 아닌 `127.0.0.1`만 사용합니다. 브라우저 탭에 완료 안내가 표시되었다면 Stillroom 창으로 직접 돌아와도 됩니다.

### 운영체제 credential 저장 오류

- macOS에서는 Stillroom의 Keychain 접근 요청을 허용합니다.
- Windows에서는 Credential Manager 사용 권한과 사용자 프로필 상태를 확인합니다.
- Linux에서는 Secret Service 호환 keyring이 실행 중인지 확인합니다.

## 참고 문서

- [Google OAuth 2.0 for iOS & Desktop Apps](https://developers.google.com/identity/protocols/oauth2/native-app)
- [Google OpenID Connect](https://developers.google.com/identity/openid-connect/openid-connect)
- [Google OAuth 2.0 보안 권장사항](https://developers.google.com/identity/protocols/oauth2/resources/best-practices)
- [Tauri Opener Plugin](https://v2.tauri.app/plugin/opener/)
- [상세 OAuth 아키텍처](docs/oauth-architecture.md)

## 검증 상태

현재 구현은 다음 검사를 통과합니다.

- TypeScript 타입 검사
- 프론트엔드 단위 테스트
- Rust OAuth 및 application 테스트
- Clippy 경고 금지 검사
- Vite 프로덕션 빌드
- Tauri macOS 앱 및 DMG 번들 빌드

