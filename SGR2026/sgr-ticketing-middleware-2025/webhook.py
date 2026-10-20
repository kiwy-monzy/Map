from fastapi import FastAPI, Request, Response
from whatsapp_bot import SGRWhatsAppBot
import hmac
import hashlib
from logger import logger

app = FastAPI()

# Initialize WhatsApp bot with your token
bot = SGRWhatsAppBot("YOUR_WHATSAPP_TOKEN")

# Your app secret from WhatsApp Business API
WHATSAPP_APP_SECRET = "YOUR_APP_SECRET"

@app.get("/webhook")
async def verify_webhook(request: Request):
    """Verify webhook for WhatsApp API"""
    params = dict(request.query_params)
    
    # Get the verify token from query parameters
    mode = params.get("hub.mode")
    token = params.get("hub.verify_token")
    challenge = params.get("hub.challenge")
    
    if mode and token:
        if mode == "subscribe" and token == "YOUR_VERIFY_TOKEN":
            logger.info("Webhook verified successfully")
            return Response(content=challenge, media_type="text/plain")
        else:
            return Response(status_code=403)

@app.post("/webhook")
async def webhook_handler(request: Request):
    """Handle incoming webhook events from WhatsApp"""
    try:
        # Verify signature
        signature = request.headers.get("X-Hub-Signature-256", "")
        if not verify_signature(await request.body(), signature):
            logger.warning("Invalid signature")
            return Response(status_code=403)
        
        # Parse the request body
        body = await request.json()
        
        # Handle the webhook event
        if body.get("object") == "whatsapp_business_account":
            for entry in body.get("entry", []):
                for change in entry.get("changes", []):
                    if change.get("value", {}).get("messages"):
                        for message in change["value"]["messages"]:
                            # Process each message
                            await process_message(message)
            
            return Response(status_code=200)
        
        return Response(status_code=404)
    
    except Exception as e:
        logger.error(f"Error processing webhook: {str(e)}")
        return Response(status_code=500)

async def process_message(message: dict):
    """Process incoming WhatsApp message"""
    try:
        # Extract message details
        message_type = message.get("type")
        
        if message_type == "text":
            # Handle text message
            await bot.handle_message({
                "from": message["from"],
                "text": message["text"]
            })
        
        # Mark message as read
        await bot.whatsapp.mark_message_as_read(message["id"])
        
    except Exception as e:
        logger.error(f"Error processing message: {str(e)}")

def verify_signature(payload: bytes, signature: str) -> bool:
    """Verify webhook signature"""
    try:
        # Remove 'sha256=' prefix
        expected_signature = signature.replace("sha256=", "")
        
        # Calculate actual signature
        key = bytes(WHATSAPP_APP_SECRET, 'utf-8')
        actual_signature = hmac.new(
            key,
            msg=payload,
            digestmod=hashlib.sha256
        ).hexdigest()
        
        return hmac.compare_digest(actual_signature, expected_signature)
    
    except Exception as e:
        logger.error(f"Error verifying signature: {str(e)}")
        return False

if __name__ == "__main__":
    import uvicorn
    uvicorn.run(app, host="0.0.0.0", port=8000) 