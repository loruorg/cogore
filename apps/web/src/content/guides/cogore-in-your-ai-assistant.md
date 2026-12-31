---
title: "How to use Cogore in Claude, ChatGPT and other AI assistants"
metaTitle: "MCP server to learn AI and system design"
description: "Connect Claude, ChatGPT, Cursor, VS Code or Codex to free lessons and drills on how language models are trained and served. The MCP server needs no key."
order: 19
published: 2027-01-01
updated: 2027-01-01
service: Claude, ChatGPT and Cursor
related: [python-workshops-in-vs-code, anki-decks, prepare-for-an-ai-lab-interview]
cta:
  text: "Ask your assistant about one lesson, then open the lesson for its lab and its quiz."
  label: "Choose a lesson"
  href: /lessons
---

Your assistant can teach from the Cogore lessons and test you with number drills. It connects to the Cogore MCP server at `https://cogore.com/mcp`. The server can only read, it is free, and it needs no key and no account.

## 1. Connect your assistant

### Claude

Open **Customize**, then **Connectors**. Choose **Add**, then **Add custom connector**, and paste `https://cogore.com/mcp`. On a Team or Enterprise plan, an owner adds it in the organization settings.

### Claude Code

```sh
claude mcp add --transport http cogore https://cogore.com/mcp
```

You can also install the plugin. It has the server and a skill that runs a study session:

```sh
claude plugin marketplace add loruorg/cogore-agent-plugin
claude plugin install cogore@cogore
```

### ChatGPT

On the web, open **Plugins**, choose the plus button, then **Add custom MCP server**. Paste `https://cogore.com/mcp` and choose **No authentication**.

### Codex

```sh
codex mcp add cogore --url https://cogore.com/mcp
```

### Cursor

Put this in `.cursor/mcp.json`:

```json
{
  "mcpServers": {
    "cogore": { "url": "https://cogore.com/mcp" }
  }
}
```

### VS Code

Put this in `.vscode/mcp.json`:

```json
{
  "servers": {
    "cogore": { "type": "http", "url": "https://cogore.com/mcp" }
  }
}
```

## 2. Ask for a lesson or a drill

- Teach me how a KV cache works from the Cogore lesson, then give me a drill on it.
- Give me five Cogore drills on training cost. Do not show the answer before I try.
- My training loss went to NaN. Which Cogore lessons should I read?
- I have an inference engineer interview in two weeks. Make a plan from Cogore lessons and labs.
- Find the Cogore lab that shows what a slow GPU does to a cluster.

The assistant gives you the address of each page that it uses. Open it for the lab, the quiz and the review cards, because these run only in the browser.

## 3. Know what each tool does

| Tool | What it does |
| --- | --- |
| `search` | Finds lessons, labs, concepts, game levels and other pages by subject |
| `read_page` | Gives the text of a page: explanation, worked numbers, exercise and cards |
| `get_drill` | Gives a calculation with new numbers, such as the size of a KV cache |
| `check_answer` | Grades your number and shows the worked solution |

A lesson and its drills are in English. Your assistant can explain them in your language.

## 4. Call it from your own program

The transport is Streamable HTTP. A tool call is one request, with no session:

```sh
curl https://cogore.com/mcp \
  -H 'content-type: application/json' \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"get_drill","arguments":{"drill":"kv-cache-size"}}}'
```

The server speaks protocol version 2026-07-28 and the four versions before it. Its source is in the [Cogore repository](https://github.com/loruorg/cogore/tree/main/packages/study/src/mcp) under the MIT license.

## What your assistant sends

The server gets the arguments of each tool call: your search words, the page or the drill, and your answer to a drill. It does not store them. Like each visit to the site, a request has an IP address and the name of the program. An answer to a drill does not count toward your streak or your progress on Cogore, because the server does not know who you are.
