export function describeAuthError(error: unknown) {
  const message = error instanceof Error ? error.message : String(error);

  if (message.includes("access_denied")) {
    return "로그인이 취소되었습니다. 준비되면 다시 시도해 주세요.";
  }

  if (message.includes("timed out")) {
    return "로그인 시간이 만료되었습니다. 다시 시도해 주세요.";
  }

  return message || "Google 로그인 중 문제가 발생했습니다.";
}

