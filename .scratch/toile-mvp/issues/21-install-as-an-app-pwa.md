# 21: Install as an app (PWA)

**What to build:** The user adds Toile to the iPad Home Screen and it opens without a network connection. The app asks for persistent storage so Safari does not delete the projects.

**Blocked by:** 04 Autosave and reopen a project

**Status:** ready-for-agent

- [ ] Web app manifest and icons made from the brand.
- [ ] A service worker keeps the app shell and the WebAssembly file, so the app opens offline.
- [ ] The app asks for persistent storage, and shows a warning if the browser does not give it.
- [ ] When a new version is available, the app shows "Reload to update".
