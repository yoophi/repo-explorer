# Repo Explorer

pnpm monorepo 기반 Tauri desktop app입니다.

## Scripts

- `pnpm dev`: Vite dev server와 Tauri dev app 실행
- `pnpm build`: desktop app frontend build
- `pnpm typecheck`: workspace TypeScript typecheck
- `pnpm tauri`: Tauri CLI 실행

## 터미널에서 실행

프로젝트 루트 또는 `apps/desktop`에서 `pnpm run tui`를 실행합니다. 터미널 앱 빌드에는 Rust 1.88 이상이 필요합니다. pnpm 없이 실행할 때는 아래 명령을 사용합니다. 다른 디렉터리에서 실행할 때는 `--manifest-path`에 `apps/tui/Cargo.toml`의 절대 경로를 지정합니다.

```sh
cargo run --locked --manifest-path apps/tui/Cargo.toml
```

| 키 | 기능 |
| --- | --- |
| `s` | 디렉터리와 탐색 깊이 입력. `Tab`으로 필드를 이동하고 `Enter`로 스캔합니다. |
| `r` | 데스크톱 앱과 공유하는 전체 카탈로그 새로고침 |
| `/` | 이름, 경로, 원격 주소, 설명, 태그, README 검색. 입력을 지우고 `Enter`를 누르면 필터가 풀립니다. |
| `↑` / `↓`, `←` / `→` | 저장소 선택, 트리 접기·펼치기, 상위·하위 항목 이동 |
| `Tab`, `PgUp` / `PgDn` | Git 상태·메타데이터와 README 간 전환 및 스크롤 |
| `e` | 설명, 태그, 고정 여부 편집. `Ctrl+S`로 저장합니다. |
| `o`, `c` | macOS에서 Finder, Terminal, iTerm2, Ghostty, WezTerm으로 열기 또는 클립보드에 절대 경로 복사 |
| `?`, `q` | 키 도움말, 종료 |

좁은 터미널에서는 `Enter`로 상세 화면을 열고 `Esc`로 목록에 돌아갑니다. 입력 필드는 `Ctrl+U`로 비울 수 있습니다. 스캔이 끝나면 이번에 찾은 저장소를 표시하며, `r`로 전체 카탈로그를 다시 볼 수 있습니다. 설명, 태그, 고정 여부는 저장소의 기존 `.repo-explorer.json`에 저장됩니다.
