import os
import asyncio
from datetime import datetime, timedelta
from sgrapi import SGRAPI
from logger import Logger

# Initialize logger
logger = Logger(__name__)

class SGRClient:
    def __init__(self):
        self.api = SGRAPI()
        self.token = None

    async def get_configurations(self):
        """Get system configurations"""
        logger.info("Getting configurations")
        return await self.api.get_configurations()

    async def search_trips(self, boarding_station_id=1, landing_station_id=6, passenger_count=1):
        """Search for available trips"""
        tomorrow = (datetime.now() + timedelta(days=1)).strftime("%Y-%m-%dT00:00:00.000Z")
        
        data = {
            "boardingStationId": boarding_station_id,
            "landingStationId": landing_station_id,
            "date": tomorrow,
            "departureDate": tomorrow,
            "returnDate": tomorrow,
            "passengerCount": passenger_count,
            "isOneWay": True,
            "isReservation": False,
            "loginType": 2,
            "boardingStationName": self.get_station_name(boarding_station_id),
            "landingStationName": self.get_station_name(landing_station_id)
        }
        
        logger.info(f"Searching trips with data: {data}")
        return await self.api.search_trips(data)

    async def choose_trip(self, trip_id):
        """Choose a specific trip"""
        data = {"choice_trip": str(trip_id)}
        logger.info(f"Choosing trip: {trip_id}")
        return await self.api.choose_trip(data)

    async def choose_railway(self, railway_id):
        """Choose a railway car"""
        data = {"choose_railway": str(railway_id)}
        logger.info(f"Choosing railway: {railway_id}")
        return await self.api.choose_railway(data)

    async def request_otp(self, phone):
        """Request OTP for authentication"""
        # Ensure phone number is properly formatted
        phone = str(phone).strip()
        if phone.startswith('255'):
            phone = phone[3:]
        elif phone.startswith('0'):
            phone = phone[1:]
            
        data = {
            "isGuestUser": True,
            "phone": phone
        }
        logger.info(f"Requesting OTP for phone: {phone}")
        try:
            response = await self.api.request_one_time_password(data)
            if response and "key" in response.get("data", {}):
                return {"key": response["data"]["key"]}
            logger.error(f"OTP request failed: {response}")
            return None
        except Exception as e:
            logger.error(f"Error requesting OTP: {str(e)}")
            return None

    async def verify_otp(self, key, code):
        """Verify OTP code"""
        data = {
            "key": key,
            "validationCode": code
        }
        logger.info(f"Verifying OTP with key: {key} and code: {code}")
        try:
            result = await self.api.verify_one_time_password(data)
            if result and isinstance(result, dict):
                if "data" in result and "token" in result["data"]:
                    self.token = result["data"]["token"]
                    return {"token": self.token}
                elif "token" in result:
                    self.token = result["token"]
                    return {"token": self.token}
            logger.error(f"OTP verification failed: {result}")
            return None
        except Exception as e:
            logger.error(f"Error verifying OTP: {str(e)}")
            return None

    async def get_available_seats(self, trip_id, boarding_station_id=1, landing_station_id=6):
        """Get available seats for a trip"""
        data = {
            "boardingStationId": boarding_station_id,
            "landingStationId": landing_station_id,
            "tripTimeTableTrainSetId": trip_id
        }
        logger.info(f"Getting available seats for trip: {trip_id}")
        return await self.api.get_available_seats(data, self.token)

    async def get_ticket_price(self, boarding_station_id=1, landing_station_id=6, ticket_type_id=4):
        """Get ticket price"""
        data = {
            "boardingStationId": boarding_station_id,
            "direction": 0,
            "landingStationId": landing_station_id,
            "routeId": 12,
            "ticketTypeId": ticket_type_id
        }
        logger.info("Getting ticket price")
        return await self.api.get_ticket_price(data, self.token)

    async def create_ticket(self, trip_id, railway_id, access_key, passenger_info):
        """Create a ticket booking"""
        data = {
            "departure": {
                "boardingStationId": passenger_info.get("boardingStationId", 1),
                "landingStationId": passenger_info.get("landingStationId", 6),
                "tripsTimeTableTrainsetId": trip_id,
                "accessKey": access_key,
                "bookingType": 0,
                "ticketTypeId": 4,
                "passengerName": passenger_info.get("name", ""),
                "railwayCarId": railway_id,
                "identityNo": passenger_info.get("identityNo", ""),
                "phone": passenger_info.get("phone", ""),
                "email": passenger_info.get("email", ""),
                "payerInformation": {
                    "payerName": passenger_info.get("payerName", ""),
                    "payerPhoneNumber": passenger_info.get("payerPhone", ""),
                    "payerEmail": passenger_info.get("payerEmail", "")
                }
            }
        }
        logger.info(f"Creating ticket for trip: {trip_id}")
        return await self.api.create_a_ticket([data], self.token)

    async def get_payment_providers(self):
        """Get active payment providers"""
        logger.info("Getting payment providers")
        return await self.api.get_active_payment_providers(self.token)

    async def get_push_payment_providers(self):
        """Get push payment providers"""
        logger.info("Getting push payment providers")
        return await self.api.get_push_payment_providers(self.token)

    async def get_ticket_details(self):
        """Get ticket details"""
        logger.info("Getting ticket details")
        return await self.api.get_ticket_details(self.token)

    def get_station_name(self, station_id):
        """Get station name from ID"""
        stations = {
            1: "Dar Es Salaam",
            2: "Pugu",
            3: "Soga",
            4: "Ruvu",
            5: "Ngerengere",
            6: "Morogoro",
            7: "Mkata",
            8: "Kilosa",
            10: "Igandu",
            11: "Dodoma"
        }
        return stations.get(station_id, "Unknown Station")

# Example usage
async def main():
    client = SGRClient()
    
    # Get configurations
    configs = await client.get_configurations()
    print("Configurations:", configs)
    
    # Search trips
    trips = await client.search_trips()
    print("Available trips:", trips)
    
    if trips and "trips" in trips and trips["trips"]:
        trip = trips["trips"][0]
        trip_id = trip.get("tripTimeTableTrainSetId")
        railway_id = trip.get("railwayCars", [{}])[0].get("id")
        
        # Choose trip and railway
        trip_choice = await client.choose_trip(trip_id)
        print("Trip choice:", trip_choice)
        
        railway_choice = await client.choose_railway(railway_id)
        print("Railway choice:", railway_choice)
        
        # Request and verify OTP
        phone = "657649154"  # Example phone number
        otp_request = await client.request_otp(phone)
        print("OTP request:", otp_request)
        
        if otp_request and "key" in otp_request:
            otp_verify = await client.verify_otp(otp_request["key"], "123456")
            print("OTP verification:", otp_verify)
            
            # Get available seats
            seats = await client.get_available_seats(trip_id)
            print("Available seats:", seats)
            
            # Get ticket price
            price = await client.get_ticket_price()
            print("Ticket price:", price)
            
            # Create ticket
            passenger_info = {
                "name": "Test User",
                "phone": phone,
                "email": "test@example.com",
                "identityNo": "20000624111080000120",
                "payerName": "Test Payer",
                "payerPhone": phone,
                "payerEmail": "test@example.com"
            }
            
            ticket = await client.create_ticket(trip_id, railway_id, otp_request["key"], passenger_info)
            print("Ticket created:", ticket)
            
            # Get payment providers
            providers = await client.get_payment_providers()
            print("Payment providers:", providers)
            
            # Get ticket details
            details = await client.get_ticket_details()
            print("Ticket details:", details)

if __name__ == "__main__":
    asyncio.run(main()) 