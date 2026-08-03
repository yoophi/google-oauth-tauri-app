import { AlertCircle, ArrowUpRight, Check, KeyRound, LoaderCircle, LogOut, ShieldCheck } from "lucide-react";
import { Avatar } from "@/components/ui/avatar";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { useAuth } from "@/features/auth";
import { GoogleMark } from "@/shared/ui/google-mark";

export function HomePage() {
  const { auth, error, isLoading, signIn, signOut, dismissError } = useAuth();
  const isSignedIn = auth?.status === "signed_in";
  const isNotConfigured = auth?.status === "not_configured";

  return (
    <main className="app-shell">
      <div aria-hidden="true" className="paper-grain" />

      <header className="topbar animate-in">
        <div className="brand-lockup">
          <span className="brand-seal">S</span>
          <span>Stillroom</span>
        </div>
        <Badge>
          <span className="mr-2 size-1.5 rounded-full bg-accent" />
          Desktop / private
        </Badge>
      </header>

      <section className="hero-grid">
        <div className="hero-copy animate-in delay-1">
          <p className="eyebrow">A quieter place to begin</p>
          <h1>
            한 번의 로그인,
            <br />
            <em>온전히 나만의 공간.</em>
          </h1>
          <p className="lede">
            브라우저에서 안전하게 Google 계정을 확인하고, 데스크톱으로 돌아오세요.
            비밀번호는 이 앱에 닿지 않습니다.
          </p>

          <div className="trust-row">
            <span>
              <ShieldCheck size={16} /> 시스템 브라우저
            </span>
            <span>
              <KeyRound size={16} /> PKCE 보호
            </span>
          </div>
        </div>

        <aside className="auth-card animate-in delay-2" aria-live="polite">
          <div className="auth-card-index">01</div>
          <div className="auth-card-rule" />

          {isLoading && !auth ? (
            <div className="auth-state centered-state">
              <LoaderCircle className="animate-spin text-accent" size={28} />
              <p>안전한 세션을 확인하는 중…</p>
            </div>
          ) : isSignedIn ? (
            <div className="auth-state">
              <div className="success-mark">
                <Check size={22} />
              </div>
              <p className="card-kicker">Welcome back</p>
              <h2>{auth.user.name}</h2>

              <div className="profile-row">
                {auth.user.pictureUrl ? (
                  <Avatar src={auth.user.pictureUrl} alt="" referrerPolicy="no-referrer" />
                ) : (
                  <span className="profile-fallback">{auth.user.name.slice(0, 1)}</span>
                )}
                <div>
                  <strong>{auth.user.email}</strong>
                  <span>Google에서 확인된 계정</span>
                </div>
              </div>

              <div className="session-note">
                <span className="pulse-dot" />
                세션이 이 기기의 보안 저장소에 연결되었습니다.
              </div>

              <Button
                variant="outline"
                className="w-full"
                disabled={isLoading}
                onClick={() => void signOut()}
              >
                {isLoading ? <LoaderCircle className="animate-spin" /> : <LogOut />}
                로그아웃
              </Button>
            </div>
          ) : (
            <div className="auth-state">
              <div className="google-orbit">
                <GoogleMark className="size-7" />
              </div>
              <p className="card-kicker">Member access</p>
              <h2>계속하려면 로그인하세요</h2>
              <p className="card-copy">
                인증은 기본 브라우저에서 진행됩니다. 이 창은 완료될 때까지 그대로 두세요.
              </p>

              {isNotConfigured && (
                <div className="configuration-note">
                  <AlertCircle size={17} />
                  <span>
                    먼저 <code>GOOGLE_OAUTH_CLIENT_ID</code>와 client secret을 설정해 주세요.
                  </span>
                </div>
              )}

              <Button
                size="lg"
                className="google-button w-full"
                disabled={isLoading || isNotConfigured}
                onClick={() => void signIn()}
              >
                {isLoading ? <LoaderCircle className="animate-spin" /> : <GoogleMark />}
                Google로 계속하기
                {!isLoading && <ArrowUpRight className="ml-auto" size={18} />}
              </Button>

              <p className="fine-print">openid · email · profile 권한만 요청합니다</p>
            </div>
          )}

          {error && (
            <button className="error-banner" onClick={dismissError} type="button">
              <AlertCircle size={16} />
              <span>{error}</span>
            </button>
          )}
        </aside>
      </section>

      <footer className="footer animate-in delay-3">
        <span>OAuth 2.0 for Desktop</span>
        <span className="footer-line" />
        <span>Local callback · OS keychain</span>
      </footer>
    </main>
  );
}
