import os
import time
import httpx
import hashlib
from dotenv import load_dotenv
from logger import logger
from datetime import datetime
from utilities import Utilities
from typing import Optional, Dict, List, Any
from pydantic import BaseModel, ValidationError, Field

# Load environment variables
load_dotenv()


class TripSearch(BaseModel):
    boardingStationId: int = Field(title="The boarding station id", ge=1, le=12)
    boardingStationName: str
    date: str
    departureDate: str
    isOneWay: Optional[bool] = True
    isReservation: Optional[bool] = False
    landingStationId: int = Field(title="The landing station id", ge=1, le=12)
    landingStationName: str
    loginType: Optional[int] = 2
    passengerCount: Optional[int] = 1
    returnDate: str = Field(
        title="The return date", default_factory=lambda: datetime.now().isoformat()
    )


class OneTimePassword(BaseModel):
    key: str = Field(title="The key to use for the OTP", min_length=36, max_length=36)
    validationCode: str = Field(
        title="The validation code to use for the OTP", min_length=6, max_length=6
    )


class OTPRequest(BaseModel):
    isGuestUser: Optional[bool] = True
    phone: str = Field(title="The phone number", min_length=9, max_length=9)


class SeatSearch(BaseModel):
    boardingStationId: int = Field(title="The boarding station id", ge=1, le=12)
    landingStationId: int = Field(title="The landing station id", ge=1, le=12)
    tripTimeTableTrainSetId: int = Field(title="The trip time table train set id", ge=1)


class SeatPriceByRoute(BaseModel):
    boardingStationId: int = Field(title="The boarding station id", ge=1, le=12)
    direction: int = Field(title="The direction", ge=0, le=1)
    landingStationId: int = Field(title="The landing station id", ge=1, le=12)
    routeId: Optional[int] = Field(title="The route id", default=12)


class BookedSeat(BaseModel):
    boardingStationId: int = Field(title="The boarding station id", ge=1, le=12)
    isForward: Optional[bool] = True
    key: Optional[str] = None
    landingStationId: int = Field(title="The landing station id", ge=1, le=12)
    luggageId: int = Field(title="The luggage id", ge=1)
    seatId: int = Field(title="The seat id", ge=1)
    trainSetRailwayCarId: int = Field(title="The train set railway car id", ge=1)
    tripsTimeTableTrainSetId: int = Field(
        title="The trips time table train set id", ge=1
    )


class TicketPrice(BaseModel):
    boardingStationId: int = Field(title="The boarding station id", ge=1, le=12)
    direction: int = (Field(title="The direction", ge=0),)
    landingStationId: int = Field(title="The landing station id", ge=1, le=12)
    routeId: Optional[int] = Field(title="The route id", default=12)
    ticketTypeId: int = Field(title="The ticket type id", ge=1)
    passengerIndex: Optional[int] = 0
    railwayCarTypeId: Optional[int] = 12
    luggageTypeId: Optional[int] = 5
    isForward: Optional[bool] = True


class PayerInformation(BaseModel):
    payerName: str = Field(title="The payer name", min_length=3, max_length=50)
    payerPhoneNumber: str = Field(
        title="The payer phone number", min_length=9, max_length=9
    )
    payerEmail: str
    payerId: Optional[str] = None


class Departure(BaseModel):
    boardingStationId: int = Field(title="The boarding station id", ge=1, le=12)
    landingStationId: int = Field(title="The landing station id", ge=1, le=12)
    tripsTimeTableTrainsetId: int = Field(
        title="The trips time table train set id", ge=1
    )
    accessKey: str = Field(title="The access key", min_length=36, max_length=36)
    bookingType: int = Field(title="The booking type", ge=0, le=1)
    ticketTypeId: int = Field(title="The ticket type id", ge=1)
    passengerName: str
    railwayCarId: int = Field(title="The railway car id", ge=1)
    identityNo: str
    phone: str = Field(title="The phone number", min_length=9, max_length=9)
    email: str
    nationalityTypeId: Optional[int] = Field(
        title="The Type of nationality ID", ge=1, default=19
    )
    isDisabledPassenger: Optional[bool] = False
    hasLuggage: Optional[bool] = False
    status: Optional[str] = None
    paymentTypeId: Optional[int] = Field(title="The payment type id", ge=1, default=96)
    directionType: Optional[int] = Field(title="The direction type", ge=0, le=1)
    luggageTypeId: Optional[int] = Field(title="The luggage type id", ge=1, default=5)
    payerInformation: PayerInformation


class CreateTicket(BaseModel):
    departure: Departure
    return_: Optional[Departure] = None


class PaymentItems(BaseModel):
    identifier: str = Field(
        title="The identifier of the ticket", min_length=10, max_length=20
    )
    price: int = Field(title="The price of the ticket", ge=1)


class CreateTicketBill(BaseModel):
    payerInformation: PayerInformation
    paymentItems: List[PaymentItems]
    issuedDevice: Optional[str] = None
    issuedBy: Optional[str] = None
    groupReference: str = Field(
        title="The group reference", min_length=10, max_length=20
    )


class Validate(object):
    @staticmethod
    async def trip_search(data: Dict[str, Any]) -> Optional[Dict[str, Any]]:
        try:
            trip_search = TripSearch(**data)
            return trip_search.model_dump()
        except ValidationError as val_error:
            logger.error(val_error.errors())
            return {}

    @staticmethod
    async def one_time_password(data: Dict[str, Any]) -> Optional[Dict[str, Any]]:
        try:
            otp = OneTimePassword(**data)
            return otp.model_dump()
        except ValidationError as val_error:
            logger.error(val_error.errors())
            return {}

    @staticmethod
    async def seat_search(data: Dict[str, Any]) -> Optional[Dict[str, Any]]:
        try:
            seat_search = SeatSearch(**data)
            return seat_search.model_dump()
        except ValidationError as val_error:
            logger.error(val_error.errors())
            return {}

    @staticmethod
    async def seat_price_by_route(data: Dict[str, Any]) -> Optional[Dict[str, Any]]:
        try:
            seat_price_by_route = SeatPriceByRoute(**data)
            return seat_price_by_route.model_dump()
        except ValidationError as val_error:
            logger.error(val_error.errors())
            return {}

    @staticmethod
    async def booked_seat(data: Dict[str, Any]) -> Optional[Dict[str, Any]]:
        try:
            booked_seat = BookedSeat(**data)
            return booked_seat.model_dump()
        except ValidationError as val_error:
            logger.error(val_error.errors())
            return {}

    @staticmethod
    async def ticket_price(data: Dict[str, Any]) -> Optional[Dict[str, Any]]:
        try:
            ticket_price = TicketPrice(**data)
            return ticket_price.model_dump()
        except ValidationError as val_error:
            logger.error(val_error.errors())
            return {}

    @staticmethod
    async def create_ticket(
        data: List[Dict[str, Any]]
    ) -> Optional[List[Dict[str, Any]]]:
        try:
            tickets = [CreateTicket(**ticket) for ticket in data]
            return [ticket.model_dump() for ticket in tickets]
        except ValidationError as val_error:
            logger.error(val_error.errors())
            return {}

    @staticmethod
    async def create_ticket_bill(data: Dict[str, Any]) -> Optional[Dict[str, Any]]:
        try:
            ticket_bill = CreateTicketBill(**data)
            return ticket_bill.model_dump()
        except ValidationError as val_error:
            logger.error(val_error.errors())
            return {}

    @staticmethod
    async def request_one_time_password(
        data: Dict[str, Any]
    ) -> Optional[Dict[str, Any]]:
        try:
            otp_request = OTPRequest(**data)
            return otp_request.model_dump()
        except ValidationError as val_error:
            logger.error(val_error.errors())
            return {}


class SGRAPI(object):
    BASE_URL = "https://sgrticket-api.trc.co.tz/TICIDIS/api/v1/DefaultConfiguration/DefaultConfiguration"

    def __init__(self) -> None:
        self.public_url = self.BASE_URL + "Public/"

    async def headers(self, token: Optional[str] = None):
        header = {}
        header["Authorization"] = f"Bearer {token}" if token else ""
        header["User-Agent"] = os.getenv("USER_AGENT", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36")
        header["CustomHeaderParam"] = os.getenv("IP_ADDRESS", "197.250.198.0")
        header["Content-MD5"] = os.getenv("MD5", "c353ba9aa1ae612b6527bf8663016d8d")
        return header

    @property
    def proxies(self):
        return None  # Disable proxies to avoid connection issues

    async def get_from_locations(self):
        """Method to get the from locations

        Returns:
            _type_: _description_
        """
        async with httpx.AsyncClient(verify=False, proxies=self.proxies) as client:
            response = await client.get(
                self.public_url + "GetTripAssignedStations",
                headers=await self.headers(),
                timeout=120,
            )
            return response.json()

    async def get_configurations(self):
        """Method to get the system configurations

        Returns:
            dict: The system configurations
        """
        try:
            logger.info("Getting system configurations")
            headers = await self.headers()
            logger.info(f"Using headers: {headers}")

            async with httpx.AsyncClient(verify=False, proxies=self.proxies) as client:
                response = await client.get(
                    self.BASE_URL + "DefaultConfiguration/DefaultConfiguration",
                    #headers=headers,
                    timeout=120,
                )
                
                logger.info(f"Get configurations response status: {response.status_code}")
                logger.info(f"Get configurations response content: {response.text}")
                
                if response.status_code == 200:
                    return response.json()
                else:
                    logger.error(f"Get configurations failed with status {response.status_code}: {response.text}")
                    return {}
                    
        except httpx.HTTPError as e:
            logger.error(f"HTTP error occurred: {str(e)}")
            return {}
        except Exception as e:
            logger.error(f"Error getting configurations: {str(e)}")
            return {}

    async def get_supported_nationalities(self):
        async with httpx.AsyncClient(verify=False, proxies=self.proxies) as client:
            response = await client.get(
                self.BASE_URL + "ConfigurationItem/NationalityTypesList",
                headers=await self.headers(),
                timeout=120,
            )
            return response.json()

    async def search_trips(self, data: Dict[str, Any]):
        """Method to search for trips

        Args:
            data (Dict[str, Any]): The data to search for trips

            Example:

            ```python
                {
                "boardingStationId": 1,
                "boardingStationName": "Dar Es Salaam",
                "date": "2024-06-18T00:00:00.000Z",
                "departureDate": "2024-06-18T00:00:00.000Z",
                "isOneWay": true,
                "isReservation": false,
                "landingStationId": 6,
                "landingStationName": "Morogoro",
                "loginType": 2,
                "passengerCount": 1,
                "returnDate": "2024-06-18T00:00:00.000Z"
                }
            ```

        Returns:
            _type_: _description_
        """
        try:
            validated_data = await Validate.trip_search(data)
            if not validated_data:
                logger.error("Invalid trip search data")
                return {}

            logger.info(f"Making trip search request with data: {validated_data}")
            headers = await self.headers()
            logger.info(f"Using headers: {headers}")

            async with httpx.AsyncClient(verify=False, proxies=self.proxies) as client:
                response = await client.post(
                    self.public_url + "SearchTrip",
                    json=validated_data,
                    timeout=180,
                    headers=headers,
                )
                
                logger.info(f"Search trips response status: {response.status_code}")
                logger.info(f"Search trips response content: {response.text}")
                
                if response.status_code == 200:
                    return response.json()
                else:
                    logger.error(f"Search trips failed with status {response.status_code}: {response.text}")
                    return {}
                    
        except httpx.HTTPError as e:
            logger.error(f"HTTP error occurred: {str(e)}")
            return {}
        except Exception as e:
            logger.error(f"Error searching trips: {str(e)}")
            return {}

    async def request_one_time_password(self, data: Dict[str, str]):
        """Method to request for a one time password

        Args:
            data (Dict[str, str]): The data to request for a one time password

            Example

            ```json
            {
                "isGuestUser": true,
                "phone": "657649154"
            }
            ```

        Returns:
            _type_: _description_
        """
        validated_user_data = await Validate.request_one_time_password(data)
        if validated_user_data:
            async with httpx.AsyncClient(verify=False, proxies=self.proxies) as client:
                response = await client.post(
                    self.BASE_URL + "User/PublicPhoneLoginSendSms",
                    json=validated_user_data,
                    timeout=180,
                    headers=await self.headers(),
                )
                return response.json()
        return {}

    async def verify_one_time_password(self, data: Dict[str, str]):
        """Method to verify one time password

        Args:
            data (Dict[str, str]): The data to verify the one time password

            Example

            ```json
            {
                "key": "7991e043-a0bb-44d3-8022-94e1732a47c2",
                "validationCode": "218463"
            }
            ```

        Returns:
            _type_: _description_
        """
        validated_user_data = await Validate.one_time_password(data)
        if validated_user_data:
            async with httpx.AsyncClient(verify=False, proxies=self.proxies) as client:
                response = await client.post(
                    self.BASE_URL + "User/PublicPhoneLogin",
                    json=validated_user_data,
                    timeout=180,
                    headers=await self.headers(),
                )
                if response.status_code == 200:
                    return response.json()
                print(response.text)
        return {}

    async def get_available_seats(
        self, data: Dict[str, Any], token: Optional[str] = None
    ):
        """Method to get available seats

        Args:
            data (Dict[str, Any]): The data to get available seats
                Example;

                ```json
                {
                    "boardingStationId": 1,
                    "landingStationId": 6,
                    "tripTimeTableTrainSetId": 1755
                }
                ```

            token (Optional[str], optional): The Access token for the user Defaults to None.

        Returns:
            _type_: _description_
        """
        validated_data = await Validate.seat_search(data)
        if validated_data:
            async with httpx.AsyncClient(verify=False, proxies=self.proxies) as client:
                response = await client.post(
                    self.public_url + "TrainSetBy",
                    json=validated_data,
                    headers=await self.headers(token),
                    timeout=180,
                )
                return response.json()
        return {}

    async def get_ticket_price_by_route(
        self, data: Dict[str, Any], token: Optional[str] = None
    ):
        """Method to get ticket price by route

        Args:
            data (Dict[str, Any]): The data to get ticket price by route
                Example;

                ```json
                {
                    "boardingStationId": 1,
                    "direction": 0,
                    "landingStationId": 6,
                    "routeId": 12
                }
                ```
            token (Optional[str], optional): _description_. Defaults to None.

        Returns:
            _type_: _description_
        """
        validated_data = await Validate.seat_price_by_route(data)
        if validated_data:
            async with httpx.AsyncClient(verify=False, proxies=self.proxies) as client:
                response = await client.post(
                    self.BASE_URL + "RouteStationPrice/GetTicketTypeListByRoute",
                    json=validated_data,
                    headers=await self.headers(token),
                    timeout=180,
                )
                return response.json()
        return {}

    async def get_ticket_price(self, data: Dict[str, Any], token: Optional[str] = None):
        validated_data = await Validate.ticket_price(data)
        if validated_data:
            async with httpx.AsyncClient(verify=False, proxies=self.proxies) as client:
                response = await client.post(
                    self.BASE_URL + "RouteStationPrice/GetPrice",
                    json=validated_data,
                    headers=await self.headers(token),
                    timeout=180,
                )
                return response.json()
        return {}

    async def create_a_booked_seat(
        self, data: Dict[str, Any], token: Optional[str] = None
    ):
        """Method to create a booked seat

        Args:
            data (Dict[str, Any]): The data to create a booked seat
                Example;
                ```json
                {
                    "boardingStationId": 1,
                    "isForward": true,
                    "key": null,
                    "landingStationId": 6,
                    "luggageId": 5,
                    "seatId": 1272,
                    "trainSetRailwayCarId": 204,
                    "tripsTimeTableTrainSetId": 1755
                }
                ```
            token (Optional[str], optional): _description_. Defaults to None.

        Returns:
            _type_: _description_
        """
        validated_data = await Validate.booked_seat(data)
        if validated_data:
            async with httpx.AsyncClient(verify=False, proxies=self.proxies) as client:
                response = await client.post(
                    self.BASE_URL + "Ticket/CreateBookedSeat",
                    json=validated_data,
                    headers=await self.headers(token),
                    timeout=180,
                )
                return response.json()
        return {"error": "Invalid data provided"}

    async def create_a_ticket(
        self, data: List[Dict[str, Any]], token: Optional[str] = None
    ):
        """Method to create a ticket

        Args:
            data (List[Dict[str, Any]]): The data to create a ticket
                Example;
                ```json
                [
                    {
                        "departure": {
                        "boardingStationId": 1,
                        "landingStationId": 6,
                        "tripsTimeTableTrainsetId": 1755,
                        "accessKey": "a489ee58-db55-4944-8e69-8eed2bd36176",
                        "bookingType": 0,
                        "ticketTypeId": 4,
                        "passengerName": "GWALUGANO",
                        "railwayCarId": 204,
                        "identityNo": "20000624111080000120",
                        "phone": "657649154",
                        "email": "kalebu@sarufi.io",
                        "nationalityTypeId": 19,
                        "isDisabledPassenger": false,
                        "hasLuggage": false,
                        "status": null,
                        "paymentTypeId": 96,
                        "luggageTypeId": 5,
                        "directionType": 0,
                        "payerInformation": {
                            "payerName": "Kalebu",
                            "payerPhoneNumber": "657649154",
                            "payerEmail": "kalebu@sarufi.io",
                            "payerId": null
                        }
                        },
                        "return": null
                    }
                ]
                ```

            token (Optional[str], optional): The Access token for the user Defaults to None.

        Returns:
            _type_: _description_
        """
        validated_data = await Validate.create_ticket(data)
        if validated_data:
            async with httpx.AsyncClient(verify=False, proxies=self.proxies) as client:
                response = await client.post(
                    self.BASE_URL + "Ticket/CreateTicket",
                    json=data,
                    headers=await self.headers(token),
                    timeout=180,
                )
            return response.json()
        return {}

    async def create_a_ticket_bill(
        self, data: Dict[str, Any], token: Optional[str] = None
    ):
        """Method to create a ticket bill

        Args:
            data (Dict[str, Any]): The data to create a ticket bill
                Example;
                ```json
                {
                    "payerInformation": {
                        "payerName": "Kalebu",
                        "payerPhoneNumber": "657649154",
                        "payerEmail": "kalebu@sarufi.io",
                        "payerId": null
                    },
                    "paymentItems": [
                        {
                        "identifier": "TRC0005cd79a6d01",
                        "price": 13000
                        }
                    ],
                    "issuedDevice": null,
                    "issuedBy": null,
                    "groupReference": "PNR0005cd79a6d00"
                }
                ```
            token (Optional[str], optional): _description_. Defaults to None.

        Returns:
            _type_: _description_
        """
        validated_data = await Validate.create_ticket_bill(data)
        if validated_data:
            async with httpx.AsyncClient(verify=False, proxies=self.proxies) as client:
                response = await client.post(
                    self.BASE_URL + "Ticket/CreateTicketBill",
                    json=validated_data,
                    headers=await self.headers(token),
                    timeout=180,
                )
                return response.json()
        return {}

    async def get_active_payment_providers(self, token: Optional[str] = None):
        async with httpx.AsyncClient(verify=False, proxies=self.proxies) as client:
            response = await client.get(
                self.BASE_URL + "Gepg/GetActivePaymentProviders",
                headers=await self.headers(token),
                timeout=180,
            )
            return response.json()

    async def get_push_pay_payment_providers(self, token: Optional[str] = None):
        async with httpx.AsyncClient(verify=False, proxies=self.proxies) as client:
            response = await client.get(
                self.BASE_URL + "Gepg/PushToPay/Operators",
                headers=await self.headers(token),
                timeout=180,
            )
            return response.json()

    async def get_control_no_by_bill_id(
        self, bill_id: str, token: Optional[str] = None, retry=0
    ):
        async with httpx.AsyncClient(verify=False, proxies=self.proxies) as client:
            response = await client.post(
                self.BASE_URL + f"Ticket/GetControlNumberByBilldId/{bill_id}",
                headers=await self.headers(token),
                timeout=120,
            )
            response_json = response.json()
            if not response_json.get("data") and retry < 10:
                time.sleep(2)
                return await self.get_control_no_by_bill_id(bill_id, token, retry + 1)
            return response_json

    async def initiate_push_to_pay(
        self, control_no: str, operator_code: str, token: Optional[str] = None
    ):
        async with httpx.AsyncClient(verify=False, proxies=self.proxies) as client:
            response = await client.post(
                self.BASE_URL
                + f"Gepg/PushToPay/{control_no}?operatorCode={operator_code}",
                headers=await self.headers(token),
                timeout=180,
            )
            return response.json()

    async def get_ticket_details(self, token: Optional[str] = None):
        async with httpx.AsyncClient(verify=False, proxies=self.proxies) as client:
            response = await client.get(
                self.BASE_URL + "Ticket/GetTicketsByUser",
                headers=await self.headers(token),
                timeout=180,
            )
            return response.json()
