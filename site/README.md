# Torero site

Run these commands from the Torero checkout with Node 24 LTS and pnpm 11.
The site imports the SDK version and the original logo outlines at build
time. It does not need Rust or a Matador token.

```sh
pnpm --dir site install --frozen-lockfile
pnpm --dir site dev
```

Before deploying:

```sh
pnpm --dir site check
pnpm --dir site build
pnpm --dir site preview
```

The [Pages workflow](../.github/workflows/site.yml) builds with
`SITE_BASE=/Torero/` for <https://hydr46605.github.io/Torero/>. Pull requests
only build and check the site. On `main`, changes to the site, logo SVGs,
Cargo manifest or workflow deploy `site/dist/` through GitHub Actions.
To rebuild manually, run **Torero site** on `main` from the Actions tab.

The playground simulates interactions locally. `src/recipes.ts` builds the
downloadable Rust programs from the displayed snippets. When changing a
recipe, check that its simulation in `src/page.ts` still matches. Compile
the downloaded `main.rs` with the dependencies shown in Quickstart; run
without arguments to check startup without connecting to Matador.

The animated mark uses the [original Torero artwork](../assets/brand/NOTICE.md).
