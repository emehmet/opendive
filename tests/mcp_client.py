"""Use the official Python SDK against a live, isolated Rust listener."""
import asyncio
import json
import sys

import httpx
from mcp import ClientSession
from mcp.client.streamable_http import streamable_http_client


async def check():
    settings = json.loads(sys.stdin.readline())
    headers = {"Authorization": "Bearer " + settings["token"]}
    async with httpx.AsyncClient(headers=headers, trust_env=False) as http:
        async with streamable_http_client(settings["url"], http_client=http) as (rx, tx, _):
            async with ClientSession(rx, tx) as session:
                meta = await session.initialize()
                assert meta.serverInfo.name == "opendive"
                tools = await session.list_tools()
                assert {t.name for t in tools.tools} == {
                    "opendive_status", "opendive_run_task", "opendive_stop", "opendive_observe"
                }
                await session.send_ping()
                for name, args in (("opendive_run_task", {"prompt": "test"}),
                                   ("opendive_observe", {})):
                    result = await session.call_tool(name, args)
                    assert result.isError
                    assert result.content[0].text == "No desktop"


if __name__ == "__main__":
    asyncio.run(check())
