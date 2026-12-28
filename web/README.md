# TaigaRS profiles

The site serves public snapshots at /p/:slug and requires sign-in for /manage and /feed. It uses Vinext, Drizzle and a D1 database bound as DB.

## Local development

Use Node 22.13+ and run these commands from web in PowerShell.

    npm ci
    npm run build
    foreach ($file in Get-ChildItem drizzle/*.sql | Sort-Object Name) {
      node --import ./scripts/sites-env.mjs ./node_modules/wrangler/bin/wrangler.js d1 execute DB --local --config dist/server/wrangler.json --persist-to .wrangler/state --file $file.FullName
    }
    npm run dev -- --hostname 127.0.0.1

Keep local development on loopback. Production requires a trusted authentication gateway that removes incoming identity headers and sets verified identity for signed-in users. Set the Worker variable AUTH_USER_HEADER to the gateway header containing a stable user ID. Without this setting all requests are anonymous. Restrict direct access to the worker. The gateway must handle /signin and /signout and validate the relative return_to path. See app/auth.ts. Provision a separate D1 database and apply the migrations in order before serving traffic. Never expose a local mock identity to the internet.

See LICENSE and NOTICE for AGPLv3 and author credit. When hosting a modified version, make its corresponding source available to remote users and update the footer link in app/layout.tsx.
