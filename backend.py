import httpx
import os
from dotenv import load_dotenv
from fastapi.responses import StreamingResponse
from fastapi import FastAPI
import json

load_dotenv()

API_KEY = os.getenv("API_KEY")
URL = "https://ai.hackclub.com/proxy/v1/chat/completions"

headers = {
    "Authorization": f"Bearer {API_KEY}",
    "Content-Type": "application/json"
}

app = FastAPI()

@app.get("/get_commentary")
async def get_commentary(event: str):
    return StreamingResponse(get_commentary_inner(event), media_type="text/plain")

async def get_commentary_inner(event: str):
    body = {
        "model": "qwen/qwen3-32b",
        "messages": [
            {"role": "user", "content": f"Tell me a joke about {event}"}
        ],
        "stream": True
    }

    async with httpx.AsyncClient() as client:
        async with client.stream("POST", URL, headers=headers, json=body) as response:
            response.raise_for_status()

            async for line in response.aiter_lines():
                if line:
                    if line.startswith("data: "):
                        data = line.split("data: ")[1]
                        if data == "[DONE]":
                            break
                        processed = json.loads(data)
                        delta = processed.get("choices", [{}])[0].get("delta", {})
                        content = delta.get("content", "")
                        if content:
                            yield content

@app.get("/")
async def root():
    return {"status": "online", "service": "commentary-api", "version": "1.0.0"}
