import httpx
from typing import Optional
from logger import logger

class WhatsApp:
    def __init__(self, token: str):
        """Initialize WhatsApp client with access token"""
        self.token = token
        self.base_url = "https://graph.facebook.com/v17.0"
        self.headers = {
            "Authorization": f"Bearer {token}",
            "Content-Type": "application/json"
        }

    async def send_message(self, to: str, text: str) -> bool:
        """Send a text message to a WhatsApp number"""
        try:
            endpoint = f"{self.base_url}/messages"
            payload = {
                "messaging_product": "whatsapp",
                "recipient_type": "individual",
                "to": to,
                "type": "text",
                "text": {"body": text}
            }

            async with httpx.AsyncClient() as client:
                response = await client.post(
                    endpoint,
                    headers=self.headers,
                    json=payload,
                    timeout=30
                )
                
                if response.status_code == 200:
                    logger.info(f"Message sent successfully to {to}")
                    return True
                else:
                    logger.error(f"Failed to send message: {response.text}")
                    return False

        except Exception as e:
            logger.error(f"Error sending message: {str(e)}")
            return False

    async def send_image(self, to: str, image_url: str, caption: Optional[str] = None) -> bool:
        """Send an image message to a WhatsApp number"""
        try:
            endpoint = f"{self.base_url}/messages"
            payload = {
                "messaging_product": "whatsapp",
                "recipient_type": "individual",
                "to": to,
                "type": "image",
                "image": {
                    "link": image_url,
                    "caption": caption
                }
            }

            async with httpx.AsyncClient() as client:
                response = await client.post(
                    endpoint,
                    headers=self.headers,
                    json=payload,
                    timeout=30
                )
                
                if response.status_code == 200:
                    logger.info(f"Image sent successfully to {to}")
                    return True
                else:
                    logger.error(f"Failed to send image: {response.text}")
                    return False

        except Exception as e:
            logger.error(f"Error sending image: {str(e)}")
            return False

    async def mark_message_as_read(self, message_id: str) -> bool:
        """Mark a message as read"""
        try:
            endpoint = f"{self.base_url}/messages"
            payload = {
                "messaging_product": "whatsapp",
                "status": "read",
                "message_id": message_id
            }

            async with httpx.AsyncClient() as client:
                response = await client.post(
                    endpoint,
                    headers=self.headers,
                    json=payload,
                    timeout=30
                )
                
                if response.status_code == 200:
                    logger.info(f"Message {message_id} marked as read")
                    return True
                else:
                    logger.error(f"Failed to mark message as read: {response.text}")
                    return False

        except Exception as e:
            logger.error(f"Error marking message as read: {str(e)}")
            return False 