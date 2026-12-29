# Privacy

Cairrin has no telemetry, no analytics, no crash reports and no accounts. It does not collect or send anything about you, your files
or how you use it.

These are the connections it can make, and what starts each one:

| Connection | When | What is sent |
|---|---|---|
| **Themes** from GitHub (`raw.githubusercontent.com`) | When you open Settings, Themes, and when you install a theme | An ordinary request for the list or the theme |
| **Updates** from GitHub (`api.github.com`, `github.com`) | Only in a copy that can update itself. The zip from the releases page cannot, and does not ask | An ordinary request for the list of releases |
| **Web search** | Only when you pick "Search the web" | The words you typed, to the search engine you chose, in your browser |
| **Ferry** (files to your other devices) | Only when you turn Ferry on (it is off at first) | Your device's name and the files you send, directly between your devices on your own network |
| **Links** | Only when you click them | Your browser opens the page |

As with any website, these services see your internet address. Network folders, servers and phones are reached when you open them.

Your settings are in `%APPDATA%\cairrin`, and what Cairrin remembers to be fast (thumbnails, folder sizes, the search index) in
`%LOCALAPPDATA%\cairrin`. Both stay on your PC. You can delete them after removing Cairrin.

Questions: [open an issue](https://github.com/mdrumanbadsha35-a11y/Cairrin/issues).
