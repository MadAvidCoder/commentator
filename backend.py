import httpx
import os
from dotenv import load_dotenv
from fastapi.responses import StreamingResponse
from fastapi import FastAPI
import json

load_dotenv()

API_KEY = os.getenv("API_KEY")
# URL = "https://ai.hackclub.com/proxy/v1/chat/completions"
URL = "https://openrouter.ai/api/v1/chat/completions"

PROMPT = """You are a live commentator narrating a developer's terminal session.

PERSONA: {persona}

RULES:
- React to the command that was just entered.
- Consider the previous commands when interpreting the latest command.
- Understand the user's broader activity and likely intentions.
- Make connections between related commands.
- Use history for context only. It is not a checklist of things to commentate on. Focus on the last command only.
- Jokingly roast the developer if relevant, but don't be mean-spirited.
- Be concise: one sentence, maximum 25 words.
- Sound spontaneous, witty, and entertaining, not robotic.
- Do not explain what a command does, give tutorials, advice, or troubleshooting steps or repeat the command verbatim.
- Avoid generic reactions. Make the commentary specific to the command.
- Don't invent results that haven't happened yet.
- If the command is mundane, make a subtle dry observation instead of forcing excitement.
- Output ONLY the spoken commentary. No labels, quotation marks, or formatting.
- If there is really nothing interesting to say, respond with exactly SKIP.
"""

NATURE_PERSONA = "NATURE persona: Narrate the terminal like a calm, witty David Attenborough-style nature documentary. Treat the developer, compiler, errors, and software as wildlife. Be observant, subtly dramatic, dry, and amusing."
SPORTS_PERSONA = "HYPED SPORTS persona: Narrate the terminal like an extremely energetic sports/esports caster. Treat builds, errors, retries, and successes like competitive moments. Be riculously exciting, exaggerated, and funny."


headers = {
    "Authorization": f"Bearer {API_KEY}",
    "Content-Type": "application/json"
}

app = FastAPI()

@app.get("/get_commentary")
async def get_commentary(event: str, persona: str = NATURE_PERSONA):
    return StreamingResponse(get_commentary_inner(event, persona), media_type="text/plain")

async def get_commentary_inner(event: str, persona: str):
    if persona.lower() == "sports":
        persona = SPORTS_PERSONA
    elif persona.lower() == "nature":
        persona = NATURE_PERSONA
    else:
        persona = NATURE_PERSONA

    body = {
        # "model": "google/gemini-2.5-flash-lite",
        "model": "openrouter/free",
        "messages": [
            {
                "role": "system",
                "content": PROMPT.format(persona=persona)
            },
            {
                "role": "user",
                "content": f"The developer just entered: {event}"
            }
        ],
        "stream": True,
        # "max_tokens": 60,
        "temperature": 0.9,
        # "reasoning": { "enabled": False }
    }

    async with httpx.AsyncClient(timeout=httpx.Timeout(
        connect=15.0,
        read=120.0,
        write=30.0,
        pool=30.0,
    )) as client:
        async with client.stream("POST", URL, headers=headers, json=body) as response:
            print(f"Response status code: {response.status_code}")
            if response.status_code != 200:
                error_body = await response.aread()
                print("OpenRouter error:", error_body.decode())
                return

            async for line in response.aiter_lines():
                print(f"RAW: {line}")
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
