# 데스크톱 테마

Repo Explorer와 `shadcn-daisy-theme`을 같은 상위 디렉터리에 체크아웃한다. 데스크톱 앱은 `@shadcn-daisy/ui`를 `link:`로 참조하므로 공용 패키지의 의존성을 먼저 설치한다. 기존 `explorer-kit` 체크아웃과 의존성 설치도 필요하다.

```sh
cd ../shadcn-daisy-theme
pnpm install --frozen-lockfile
cd ../repo-explorer
pnpm install --frozen-lockfile
```

앱 오른쪽 상단에서 `System` 또는 daisyUI 테마 35종을 선택할 수 있다. `System`은 운영체제의 밝은 화면과 어두운 화면 설정을 따른다. 선택한 테마는 다음 실행에도 적용된다.
