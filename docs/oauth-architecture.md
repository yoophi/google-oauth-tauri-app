# Google OAuth 아키텍처

## 결정

이 앱은 macOS, Windows, Linux 데스크톱을 대상으로 Google이 권장하는 loopback IP redirect를 선택합니다. 커스텀 URI scheme은 앱 사칭 위험과 운영체제 등록 차이가 있고, 내장 WebView 인증은 사용자의 기존 브라우저 세션과 보안 신뢰를 활용하지 못하므로 사용하지 않습니다. OOB copy/paste 방식도 지원 종료되어 제외합니다.

```mermaid
sequenceDiagram
    actor User as 사용자
    participant App as Tauri 앱
    participant Loopback as 127.0.0.1 임시 서버
    participant Browser as 시스템 브라우저
    participant Google as Google OAuth
    participant Keychain as OS 보안 저장소

    User->>App: Google로 계속하기
    App->>Loopback: 임의 포트 listen
    App->>App: PKCE verifier/challenge + state 생성
    App->>Browser: 인증 URL 열기
    Browser->>Google: 로그인 및 동의
    Google-->>Loopback: authorization code + state
    Loopback-->>Browser: 앱으로 돌아가기 안내
    App->>App: state 검증
    App->>Google: code + PKCE verifier 교환
    Google-->>App: access token + refresh token
    App->>Google: OpenID userinfo 조회
    App->>Keychain: refresh token 저장
    App-->>User: 로그인된 프로필 표시
```

## 깊은 인증 모듈

프론트엔드는 `getState`, `signIn`, `signOut` 세 동작만 알고 있습니다. `GoogleAuthService` 인터페이스 뒤에서 동시 로그인 직렬화, 세션 복원, 만료된 credential 제거, 로컬 로그아웃, best-effort 원격 revoke를 처리합니다.

Google만 지원하므로 범용 provider 레지스트리나 provider 선택 모델은 만들지 않았습니다. 실제로 바뀌는 seam만 둡니다.

- `GoogleOAuthGateway`: 네트워크 OAuth 흐름. 실제 Google 어댑터와 테스트 fake가 사용합니다.
- `CredentialStore`: 운영체제 키체인 어댑터와 인메모리 테스트 fake가 사용합니다.
- `ExternalBrowser`: Tauri opener 어댑터와 테스트 fake가 사용합니다.

## 토큰 수명 주기

- access token: Rust 프로세스 메모리에만 존재하며 프론트엔드로 반환하지 않습니다.
- refresh token: OS credential store에만 저장합니다.
- 프로필: `sub`, 이메일, 확인 여부, 표시 이름, 사진 URL만 프론트엔드에 전달합니다.
- 앱 시작: 저장된 refresh token으로 새 access token을 받고 사용자 정보를 다시 확인합니다.
- refresh 거부: credential을 삭제하고 signed-out 상태로 돌아갑니다.
- 로그아웃: 로컬 credential과 메모리를 먼저 지운 뒤 Google revoke endpoint 호출을 시도합니다.

## 보안 속성

- `127.0.0.1`만 bind하며 LAN 인터페이스에 노출하지 않습니다.
- 로그인마다 운영체제가 고른 임의 포트를 사용합니다.
- 콜백은 3분 후 만료됩니다.
- OAuth HTTP client는 redirect follow를 비활성화해 token endpoint 요청의 SSRF 위험을 줄입니다.
- PKCE `S256`은 가로챈 authorization code의 재사용을 막습니다.
- `state` 일치는 로그인 CSRF를 방지합니다.
- client secret과 토큰을 JavaScript bundle에 포함하지 않습니다. Desktop 바이너리의 client secret은 추출 가능하므로 PKCE와 `state`를 실질적인 보호 수단으로 사용합니다.
