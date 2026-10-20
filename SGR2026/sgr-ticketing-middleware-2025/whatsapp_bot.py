from typing import Dict, Any, Optional
import asyncio
from medula import sarufi_to_sgr_mapper, SGRFormatter, APIGateway
from models import Caches
from logger import logger
from whatsapp import WhatsApp
from utilities import Utilities

class SGRWhatsAppBot:
    def __init__(self, token: str):
        """Initialize WhatsApp bot with token"""
        self.whatsapp = WhatsApp(token)
        self.api_gateway = APIGateway()
        
    async def handle_message(self, message: Dict[str, Any]):
        """Handle incoming WhatsApp messages"""
        try:
            chat_id = message.get('from')
            text = message.get('text', {}).get('body', '')
            
            # Get or create cache for this chat
            cache = Caches.latest_by_chat_id(chat_id)
            if not cache:
                cache = Caches(chat_id=chat_id).save()
            
            # Handle language selection first
            if not cache.lang:
                menu = Utilities.build_menu(
                    body="Welcome to SGR Ticketing Bot! Please select your language.\nKaribu kwenye SGR Ticketing Bot! Tafadhali chagua lugha.",
                    button="Select Language / Chagua Lugha",
                    title="Language Selection / Uchaguzi wa Lugha",
                    rows=[
                        {"id": "en", "title": "English", "description": "Continue in English"},
                        {"id": "sw", "title": "Swahili", "description": "Endelea kwa Kiswahili"}
                    ]
                )
                await self.send_menu(chat_id, menu)
                return

            if text.lower() in ['en', 'english']:
                cache.update(lang='en')
                stations = await self.api_gateway.get_from_locations({}, cache)
                menu = Utilities.build_menu(
                    body="Please select your boarding station",
                    button="Select Station",
                    title="Available Stations",
                    rows=[{"id": str(station['id']), "title": station['name'], 
                          "description": f"Station {station['id']}"} 
                          for station in stations.get("data", [])]
                )
                await self.send_menu(chat_id, menu)
                return
            elif text.lower() in ['sw', 'swahili']:
                cache.update(lang='sw')
                stations = await self.api_gateway.get_from_locations({}, cache)
                menu = Utilities.build_menu(
                    body="Tafadhali chagua kituo cha kuanzia",
                    button="Chagua Kituo",
                    title="Vituo Vilivyopo",
                    rows=[{"id": str(station['id']), "title": station['name'], 
                          "description": f"Kituo {station['id']}"} 
                          for station in stations.get("data", [])]
                )
                await self.send_menu(chat_id, menu)
                return

            # Map the message to SGR format and determine stage
            stage = self.determine_stage(cache)
            mapped_data = await sarufi_to_sgr_mapper.map_sarufi_to_sgr(
                {"text": text, "lang": cache.lang, "chat_id": chat_id}, 
                stage,
                cache
            )

            # Process with API Gateway
            response = await self.api_gateway.run(stage=stage, data=mapped_data)
            
            # Format and send response
            formatted = SGRFormatter.format_response(response, stage, cache, cache.lang)
            await self.send_formatted_response(chat_id, formatted)

        except Exception as e:
            logger.error(f"Error handling message: {str(e)}")
            await self.send_message(chat_id, "Sorry, an error occurred. Please try again.")

    def determine_stage(self, cache: Caches) -> str:
        """Determine the current stage based on cache state"""
        if not cache.boarding_station_id:
            return "get_from_locations"
        elif not cache.landing_station_id:
            return "get_to_locations"
        elif not cache.travel_date:
            return "search_available_trips"
        elif not cache.trip_time_table_train_set_id:
            return "choose_trip"
        elif not cache.railway_id:
            return "choose_railway"
        elif not cache.access_token:
            return "request_one_time_password"
        elif not cache.seat_id:
            return "get_available_seats"
        elif not cache.ticket_no:
            return "create_a_ticket"
        else:
            return "create_ticket_bill"

    async def send_formatted_response(self, chat_id: str, formatted: Dict[str, Any]):
        """Send formatted response to WhatsApp"""
        if isinstance(formatted, dict):
            if "text" in formatted:
                await self.send_message(chat_id, formatted["text"])
            
            if "medias" in formatted:
                for media in formatted["medias"].get("images", []):
                    await self.send_image(chat_id, media["link"], media.get("caption"))
            
            if "body" in formatted:  # It's a menu
                await self.send_menu(chat_id, formatted)

    async def send_message(self, chat_id: str, text: str):
        """Send text message to WhatsApp"""
        await self.whatsapp.send_message(chat_id, text)

    async def send_image(self, chat_id: str, image_url: str, caption: Optional[str] = None):
        """Send image message to WhatsApp"""
        await self.whatsapp.send_image(chat_id, image_url, caption)

    async def send_menu(self, chat_id: str, menu: Dict[str, Any]):
        """Send interactive menu to WhatsApp"""
        # Format menu as a text message with options
        message = f"*{menu.get('title', '')}*\n\n"
        message += f"{menu.get('body', '')}\n\n"
        
        for i, row in enumerate(menu.get('rows', []), 1):
            message += f"{i}. *{row['title']}*\n"
            if 'description' in row:
                message += f"   {row['description']}\n"
        
        message += f"\n{menu.get('button', 'Select an option')}"
        await self.send_message(chat_id, message)

# Example of message flow:
"""
1. User sends: "Hello"
Bot responds: 
*Language Selection / Uchaguzi wa Lugha*

Welcome to SGR Ticketing Bot! Please select your language.
Karibu kwenye SGR Ticketing Bot! Tafadhali chagua lugha.

1. *English*
   Continue in English
2. *Swahili*
   Endelea kwa Kiswahili

Select Language / Chagua Lugha

2. User sends: "English"
Bot responds:
*Available Stations*

Please select your boarding station

1. *Dar Es Salaam*
   Station 1
2. *Pugu*
   Station 2
...

Select Station

3. User selects station -> Shows destination stations
4. User selects destination -> Asks for travel date
5. User provides date -> Shows available trips
6. User selects trip -> Shows available carriages
7. User selects carriage -> Requests phone number
8. User provides phone -> Sends OTP
9. User verifies OTP -> Shows seat map
10. User selects seat -> Requests passenger details
11. User provides details -> Shows payment options
12. User pays -> Shows ticket details
"""

async def main():
    # Initialize bot with your WhatsApp token
    bot = SGRWhatsAppBot("YOUR_WHATSAPP_TOKEN")
    
    # Example of handling a message
    message = {
        "from": "255123456789",
        "text": {"body": "Hello"}
    }
    await bot.handle_message(message)

if __name__ == "__main__":
    asyncio.run(main()) 