import random
from sgrapi import SGRAPI
from typing import Dict, Any, Optional
from models import Caches
from logger import logger
from media import seatmap_to_url
from utilities import Utilities

sgrapi = SGRAPI()


class sarufi_to_sgr_mapper(object):
    sarufi_to_sgr = {}

    MNO_mapper = {
        "TIGO": "PSP001",
        "VODACOM": "PSPOO2",
        "AIRTEL": "PSP003",
        "HALOTEL": "PSP004",
        "TTCL": "PSP005",
    }

    railway_car_mapper = {
        "ECONOMY": lambda: random.randint(194, 204),
        "BUSINESS": lambda: random.randint(191, 193),
    }

    from_mapper = {
        "1718794294685": 1,
        "1718794358821": 2,
        "1718794387934": 3,
        "1718794396696": 4,
        "1718794425643": 5,
        "1718794432052": 6,
        "1720125549562": 1,
        "1720125617395": 2,
        "1720125634319": 3,
        "1720125650981": 4,
        "1720125660614": 5,
        "1720125670197": 6,
        "1721852552178": 7,
        "1721852566793": 8,
        "1721853050687": 7,
        "1721853061418": 8,
        "1721854012771": 10,
        "1721854092784": 11,
        "1721854208857": 10,
        "1721854214009": 11,
    }

    named_mapper = {
        1: "Dar Es Salaam",
        2: "Pugu",
        3: "Soga",
        4: "Ruvu",
        5: "Ngerengere",
        6: "Morogoro",
        7: "Mkata",
        8: "Kilosa",
        10: "Igandu",
        11: "Dodoma",
    }

    to_mapper = {
        "1718794480149": 6,
        "1718794496831": 5,
        "1718794503384": 4,
        "1718794516185": 3,
        "1718794520733": 2,
        "1718794524592": 1,
        "1720125894519": 6,
        "1720125969046": 5,
        "1720125977604": 4,
        "1720125986533": 3,
        "1720125995718": 2,
        "1720126005839": 1,
        "1721853099484": 7,
        "1721853118919": 8,
        "1721852900495": 7,
        "1721852953235": 8,
        "1721854239068": 10,
        "1721854244205": 11,
        "1721854154971": 10,
        "1721854165135": 11,
    }

    resident_mapper = {}

    adult_mapper = {}

    @staticmethod
    async def map_sarufi_to_sgr(
        sarufi_data: Dict[str, Any], stage: str, cache: Optional[Caches] = None
    ):
        if stage == "search_available_trips":
            if sarufi_data.get("lang", "sw") == "sw":
                boarding_station_id = sarufi_to_sgr_mapper.from_mapper.get(
                    sarufi_data.get("choice_kata_tiketi", "")
                )
                landing_station_id = sarufi_to_sgr_mapper.to_mapper.get(
                    sarufi_data.get("choice_unapakwenda", "")
                )
                boarding_name = sarufi_to_sgr_mapper.named_mapper.get(
                    boarding_station_id, ""
                )
                landing_name = sarufi_to_sgr_mapper.named_mapper.get(
                    landing_station_id, ""
                )

                travel_date = await Utilities.date_to_iso(
                    sarufi_data.get("chagua_muda_wa_kusafiri", "")
                )

                passenger_count = int(sarufi_data.get("no_of_passengers", 0))
            else:
                boarding_station_id = sarufi_to_sgr_mapper.from_mapper.get(
                    sarufi_data.get("choice_en_kata_tiketi", "")
                )
                landing_station_id = sarufi_to_sgr_mapper.to_mapper.get(
                    sarufi_data.get("choice_en_unapokwenda", "")
                )
                boarding_name = sarufi_to_sgr_mapper.named_mapper.get(
                    boarding_station_id, ""
                )
                landing_name = sarufi_to_sgr_mapper.named_mapper.get(
                    landing_station_id, ""
                )
                travel_date = await Utilities.date_to_iso(
                    sarufi_data.get("en_chagua_muda_wa_kusafiri", "")
                )

                passenger_count = int(sarufi_data.get("en_no_of_passengers", 0))

            return {
                "boardingStationId": boarding_station_id,
                "boardingStationName": boarding_name,
                "date": travel_date,
                "departureDate": travel_date,
                "isOneWay": True,
                "isReservation": False,
                "landingStationId": landing_station_id,
                "landingStationName": landing_name,
                "loginType": 2,
                "passengerCount": passenger_count,
                "returnDate": travel_date,
            }

        elif stage == "request_one_time_password":
            return {"isGuestUser": True, "phone": cache.chat_id[-9:]}

        elif stage == "verify_one_time_password":
            if sarufi_data.get("lang", "sw") == "sw":
                return {
                    "key": cache.access_key,
                    "validationCode": sarufi_data.get("otp"),
                }
            return {
                "key": cache.access_key,
                "validationCode": sarufi_data.get("en_otp"),
            }
        elif stage == "get_available_seats":
            return {
                "boardingStationId": cache.boarding_station_id,
                "landingStationId": cache.landing_station_id,
                "tripTimeTableTrainSetId": cache.trip_time_table_train_set_id,
            }
        elif stage == "get_ticket_price":
            return {
                "boardingStationId": cache.boarding_station_id,
                "direction": 0,
                "landingStationId": cache.landing_station_id,
                "routeId": 12,
                "ticketTypeId": 4,
            }
        elif stage == "create_a_booked_seat":
            for seat in cache.data:
                if (
                    seat.get("columnDescription")
                    == sarufi_data.get("selected_seat", "")[0]
                ):
                    if (
                        seat.get("rowDescription")
                        == sarufi_data.get("selected_seat", "")[1:].strip()
                    ):
                        cache.update(
                            seat_id=seat.get("id"),
                            direction_type=seat.get("rotation"),
                        )
                        break

            return {
                "boardingStationId": cache.boarding_station_id,
                "isForward": True,
                "key": None,
                "landingStationId": cache.landing_station_id,
                "luggageId": 5,
                "seatId": cache.seat_id,
                "trainSetRailwayCarId": cache.railway_id,
                "tripsTimeTableTrainSetId": cache.trip_time_table_train_set_id,
            }
        elif stage == "create_a_ticket":
            if sarufi_data.get("lang", "sw") == "sw":
                passenger_name = sarufi_data.get("passport_number", "")
                identity_no = sarufi_data.get("email", "")
                email = sarufi_data.get("choice_email", "")
                namba_ya_malipo = sarufi_data.get("booking_confirmation", "")
            else:
                passenger_name = sarufi_data.get("en_passport_number", "")
                identity_no = sarufi_data.get("en_email", "")
                email = sarufi_data.get("choice_en_email", "")
                namba_ya_malipo = sarufi_data.get("en_booking_confirmation", "")

            if len(namba_ya_malipo) == 10 or len(namba_ya_malipo) == 12:
                namba_ya_malipo = namba_ya_malipo[-9:]
            else:
                namba_ya_malipo = cache.chat_id[-9:]

            departures = [
                {
                    "departure": {
                        "boardingStationId": cache.boarding_station_id,
                        "landingStationId": cache.landing_station_id,
                        "tripsTimeTableTrainsetId": cache.trip_time_table_train_set_id,
                        "accessKey": cache.access_key,
                        "bookingType": 0,
                        "ticketTypeId": 4,
                        "passengerName": passenger_name.upper(),
                        "railwayCarId": cache.railway_id,
                        "identityNo": identity_no,
                        "phone": namba_ya_malipo,
                        "email": email,
                        "nationalityTypeId": 19,
                        "isDisabledPassenger": False,
                        "hasLuggage": False,
                        "status": None,
                        "paymentTypeId": 96,
                        "luggageTypeId": 5,
                        "directionType": 0,
                        "payerInformation": {
                            "payerName": passenger_name,
                            "payerPhoneNumber": namba_ya_malipo,
                            "payerEmail": email,
                            "payerId": None,
                        },
                    },
                    "return": None,
                }
            ]

            passenger_count = int(sarufi_data.get("no_of_passengers", 0))
            if passenger_count > 1:
                for passenger_index in range(1, passenger_count):
                    if sarufi_data.get("lang", "sw") == "sw":
                        n_passenger_name = sarufi_data.get(
                            f"passport{passenger_index+1}", ""
                        )
                        n_passport_number = sarufi_data.get(
                            f"email{passenger_index+1}", ""
                        )
                        n_email = sarufi_data.get(
                            f"choice_email{passenger_index+1}", ""
                        )
                    else:
                        n_passenger_name = sarufi_data.get(
                            f"en_passport{passenger_index+1}", ""
                        )
                        n_passport_number = sarufi_data.get(
                            f"en_email{passenger_index+1}", ""
                        )
                        n_email = sarufi_data.get(
                            f"choice_en_email{passenger_index+1}", ""
                        )
                    departures.append(
                        {
                            "departure": {
                                "boardingStationId": cache.boarding_station_id,
                                "landingStationId": cache.landing_station_id,
                                "tripsTimeTableTrainsetId": cache.trip_time_table_train_set_id,
                                "accessKey": cache.access_key,
                                "bookingType": 0,
                                "ticketTypeId": 4,
                                "passengerName": n_passenger_name.upper(),
                                "railwayCarId": cache.railway_id,
                                "identityNo": n_passport_number,
                                "phone": namba_ya_malipo,
                                "email": n_email,
                                "nationalityTypeId": 19,
                                "isDisabledPassenger": False,
                                "hasLuggage": False,
                                "status": None,
                                "paymentTypeId": 96,
                                "luggageTypeId": 5,
                                "directionType": 0,
                                "payerInformation": {
                                    "payerName": passenger_name,
                                    "payerPhoneNumber": namba_ya_malipo,
                                    "payerEmail": email,
                                    "payerId": None,
                                },
                            },
                            "return": None,
                        }
                    )
            access_keys_map = cache.data
            for departure in departures:
                for seat_id in access_keys_map:
                    departure["departure"]["accessKey"] = access_keys_map.get(
                        seat_id, ""
                    )

            print("len of departures", len(departures))
            print("departures", departures)
            return departures

        elif stage == "create_ticket_bill":

            payment_items = []
            for ticket_no in cache.data.get("ticketsNo", []):
                payment_items.append(
                    {
                        "identifier": ticket_no,
                        "price": cache.price,
                    }
                )

            return {
                "payerInformation": {
                    "payerName": cache.passenger_name,
                    "payerPhoneNumber": cache.payment_phone_number,
                    "payerEmail": cache.payer_email,
                    "payerId": None,
                },
                "paymentItems": payment_items,
                "issuedDevice": None,
                "issuedBy": None,
                "groupReference": cache.pnr_code,
            }

        else:
            return {}


class SGRFormatter(object):
    @staticmethod
    def format_response(
        response: Dict[str, Any],
        stage: str,
        cache: Optional[Caches] = None,
        lang: Optional[str] = "sw",
    ):
        if stage == "search_available_trips":
            rows = []
            for trip in response.get("data"):
                row = {}
                row["id"] = str(trip.get("tripTimeTableTrainSetId"))
                row["title"] = f"{trip.get('startTime')} - {trip.get('endTime')}"
                row["description"] = (
                    f'{trip.get("tripName")} / {trip.get("tripsPrice")}{trip.get("tripsPriceCurrency")}'
                )
                rows.append(row)
            if lang == "sw":
                return Utilities.build_menu(
                    body="Chagua Treni unayotaka kusafiri nayo",
                    button="Chagua Treni",
                    title="Treni Zinazopatikana",
                    rows=rows,
                )
            return Utilities.build_menu(
                body="Choose the train you want to travel with",
                button="Choose Train",
                title="Available Trains",
                rows=rows,
            )

        elif stage == "choose_trip":
            rows = []
            cars_map = {
                191: "BCB KIOSK",
                192: "BCB disabled",
                193: "BCB NORMAL",
                194: "ECB disabled",
                195: "ECB NORMAL",
                196: "ECB NORMAL",
                197: "ECB NORMAL",
                198: "ECB NORMAL",
                199: "ECB NORMAL",
                200: "ECB NORMAL",
                201: "ECB NORMAL",
                202: "ECB NORMAL",
                203: "ECB NORMAL",
                204: "ECB NORMAL",
            }
            if lang == "sw":
                for index, railway_car in enumerate(response):
                    row = {}
                    if railway_car.get("emptySeats", 0) > 0:
                        row["id"] = str(railway_car.get("id"))
                        row["title"] = (
                            f"{index+1}. {railway_car.get('typeName')} {cars_map.get(railway_car.get('id'), '')[4:].title()}"
                        )
                        row["description"] = (
                            f"Siti Zilizopo: {railway_car.get('emptySeats')}"
                        )
                        rows.append(row)
                        if index == 9:
                            break

                if not rows:
                    # Add a dummy row to avoid breaking the menu
                    row = {
                        "id": "0",
                        "title": "Hakuna siti zilizopo",
                        "description": "Hakuna siti zilizopo",
                    }
                    rows.append(row)

                return Utilities.build_menu(
                    body="Chagua Behewa ambalo ungependa kusafiri",
                    button="Chagua Behewa",
                    title="Gari za Treni",
                    rows=rows,
                )
            for index, railway_car in enumerate(response):
                row = {}
                if railway_car.get("emptySeats", 0) > 0:
                    row["id"] = str(railway_car.get("id"))
                    row["title"] = (
                        f"{index+1}. {railway_car.get('typeName')} {cars_map.get(railway_car.get('id'), '')[4:].title()}"
                    )
                    row["description"] = (
                        f"Available seats {railway_car.get('emptySeats')}"
                    )
                    rows.append(row)
                    if index == 9:
                        break

            if not rows:
                # Add a dummy row to avoid breaking the menu
                row = {
                    "id": "0",
                    "title": "No available seats",
                    "description": "No available seats",
                }

            return Utilities.build_menu(
                body="Choose the carriage you would like to travel with",
                button="Choose Carriage",
                title="Train Carriages",
                rows=rows,
            )

        elif stage == "get_available_seats":
            random_example_seat = random.choice(["A1", "A2", "B1", "B2", "C1", "C2"])
            if lang == "sw":
                text = f"\n\n_Kwa mfano, kama ungependa kukaa siti {random_example_seat} , tafadhali andika {random_example_seat}, au kama ni mbili A1, A2._"
            else:
                text = f"\n\n_For example, if you would like to sit in seat {random_example_seat}, please write {random_example_seat}, or if it is two A1, A2._"
            url = seatmap_to_url(response)
            if url:
                return {
                    "medias": {
                        "images": [
                            {
                                "link": url,
                                "caption": text,
                            }
                        ]
                    },
                }

            return {"text": text}

        elif stage == "request_one_time_password":
            return {
                "text": "One time password sent successfully",
            }

        elif stage == "verify_one_time_password":
            return {
                "text": "One time password verified successfully",
            }

        elif stage == "get_available_seats":
            return {
                "text": "Available seats fetched successfully",
            }
        elif stage == "get_ticket_price":
            return {
                "text": "Ticket price fetched successfully",
            }

        elif stage == "create_a_booked_seat":
            return {
                "text": "Booked seat created successfully",
            }

        elif stage == "create_a_ticket":
            ticket_no = response.get("ticketsNo")
            if lang == "sw":
                if len(ticket_no) == 1:
                    prefix = f"Nimeweza kukata tiketi yako,ingawa bado hailipiwa.\n\nTiketi No: *{ticket_no[0]}*\n"
                else:
                    prefix = f"Nimeweza kukata tiketi zako, ingawa bado hazijalipiwa.\n\nTiketi No: *{', '.join(ticket_no)}*\n"
                response = (
                    prefix
                    + f"Kiasi cha Malipo : *{cache.price * len(ticket_no)}*\n\nSafari yako itaanza kutoka *{cache.boarding_station_name}* hadi *{cache.landing_station_name}*.\nTarehe ya Safari ni: *{cache.departure_date}*"
                    ""
                )
            else:
                if len(ticket_no) == 1:
                    prefix = f"I have been able to book your ticket, although it has not yet been paid for.\n\nTicket No: *{ticket_no[0]}*\n"
                else:
                    prefix = f"I have been able to book your tickets, although they have not yet been paid for.\n\nTicket No: *{', '.join(ticket_no)}*\n"
                response = (
                    prefix
                    + f"Payment Amount : *{cache.price * len(ticket_no)}*\n\nYour trip will start from *{cache.boarding_station_name}* to *{cache.landing_station_name}*.\nDate of the trip is: *{cache.departure_date}*"
                )
            return {"text": response}

        elif stage == "create_ticket_bill":
            return {
                "text": "Ticket bill created successfully",
            }

        elif stage == "get_active_payment_providers":
            return {
                "text": "Active payment providers fetched successfully",
            }

        elif stage == "get_push_payment_providers":
            return {
                "text": "Push payment providers fetched successfully",
            }

        elif stage == "get_control_number":
            return {
                "text": "Control number fetched successfully",
            }

        elif stage == "intiate_push_payment":
            return {
                "text": "Push payment initiated successfully",
            }

        elif stage == "get_ticket_details":
            ticket_message = ""
            if lang == "sw":
                for ticket in response:
                    if (
                        ticket["statusValue"].lower() == "sold"
                        and ticket["ticketReportStatusValue"].lower() == "active"
                    ):
                        ticket_message += f"""
_Ndugu {ticket["passengerName"]},_

Malipo ya tiketi ya SGR yamepokelewa. 

Safari yako ni ya {ticket["boardingStation"]}-{ticket["landingStation"]} tarehe ya kusafiri ni {ticket["boardingDate"].split("T")[0]} saa {ticket["boardingTime"]} 

Namba ya behewa: {ticket["railwayCarOrderNo"]} 
Namba ya kiti: {ticket["seat"]}
Namba ya tiketi: {ticket["ticketNo"]}
Daraja: {ticket["railwayCarType"]}

_Fika stesheni masaa 2 kabla ya muda wa kuondoka kwa treni._
"""
                    else:
                        ticket_message += f"""
_Ndugu {ticket["passengerName"]},_

Malipo ya tiketi ya SGR ya safari {ticket["boardingStation"]}-{ticket["landingStation"]} hayajapokelewa. Tafadhali lipia tiketi yako ili kuhakikisha nafasi yako ya safari.

Tarehe ya safari ni {ticket["boardingDate"].split("T")[0]} saa {ticket["boardingTime"]} 

Namba ya behewa: {ticket["railwayCarOrderNo"]}
Namba ya kiti: {ticket["seat"]}
Namba ya tiketi: {ticket["ticketNo"]}
Daraja: {ticket["railwayCarType"]}
"""
            else:
                for ticket in response:
                    if (
                        ticket["statusValue"].lower() == "sold"
                        and ticket["ticketReportStatusValue"].lower() == "active"
                    ):
                        ticket_message += f"""
Dear {ticket["passengerName"]},

Your SGR ticket payment has been received.

Your journey is from {ticket["boardingStation"]} to {ticket["landingStation"]} on {ticket["boardingDate"].split("T")[0]} at {ticket["boardingTime"]} 

Coach number: {ticket["railwayCarOrderNo"]} 
Seat number: {ticket["seat"]}
Ticket number: {ticket["ticketNo"]}
Class: {ticket["railwayCarType"]}
        """
                    else:
                        ticket_message += f"""
Dear {ticket["passengerName"]},

Payment for your SGR ticket from {ticket["boardingStation"]} to {ticket["landingStation"]} has not been received. Please pay for your ticket to secure your seat.

Date of travel is {ticket["boardingDate"].split("T")[0]} at {ticket["boardingTime"]} 

Coach number: {ticket["railwayCarOrderNo"]}
Seat number: {ticket["seat"]}
Ticket number: {ticket["ticketNo"]}
Class: {ticket["railwayCarType"]}
"""

            return {"text": ticket_message}


class APIGateway(object):
    def __init__(self):
        self.func_mapper = {
            "choose_trip": self.choose_trip,
            "choose_railway": self.choose_railway,
            "get_from_locations": self.get_from_locations,
            "get_to_locations": self.get_to_locations,
            "get_configurations": self.get_configurations,
            "search_available_trips": self.search_available_trips,
            "request_one_time_password": self.request_one_time_password,
            "verify_one_time_password": self.verify_one_time_password,
            "get_available_seats": self.get_available_seats,
            "get_ticket_price": self.get_ticket_price,
            "create_a_booked_seat": self.create_a_booked_seat,
            "create_a_ticket": self.create_a_ticket,
            "create_ticket_bill": self.create_ticket_bill,
            "get_active_payment_providers": self.get_active_payment_providers,
            "get_push_payment_providers": self.get_push_payment_providers,
            "get_control_number": self.get_control_number,
            "initiate_push_payment": self.initiate_push_payment,
            "get_ticket_details": self.get_ticket_details,
        }

    async def get_from_locations(
        self, data: Dict[str, Any], cache: Optional[Caches] = None
    ):
        return await sgrapi.get_from_locations()

    async def get_to_locations(
        self, data: Dict[str, Any], cache: Optional[Caches] = None
    ):
        return await sgrapi.get_to_locations()

    async def get_configurations(
        self, data: Dict[str, Any], cache: Optional[Caches] = None
    ):
        return await sgrapi.get_configurations()

    async def search_available_trips(
        self, data: Dict[str, Any], cache: Optional[Caches] = None
    ):
        logger.info("Searching available trips")
        search_params = await sarufi_to_sgr_mapper.map_sarufi_to_sgr(
            data, "search_available_trips"
        )
        response = await sgrapi.search_trips(search_params)
        response_data = response.get("data")
        if response_data:
            cache.update(
                data=response.get("data"),
                boarding_station_id=search_params.get("boardingStationId"),
                landing_station_id=search_params.get("landingStationId"),
                boarding_station_name=search_params.get("boardingStationName"),
                landing_station_name=search_params.get("landingStationName"),
                departure_date=search_params.get("departureDate"),
            )
            logger.info(response)
            formatted_response = SGRFormatter.format_response(
                response,
                "search_available_trips",
                cache=cache,
                lang=data.get("lang", "sw"),
            )
            return formatted_response
        if data.get("lang", "sw") == "sw":
            body_text = "Hakuna Treni yoyote kwa siku hiyo. Tafadhali jaribu tena.."
            menyu_kuu = "Menyu kuu"
            menyu_kuu_id = "salamu"
            badili_siku = "Badili siku"
            badili_siku_id = "no_of_passengers"
        else:
            body_text = "No trains available for that day. Please try again."
            menyu_kuu = "Main Menu"
            menyu_kuu_id = "greetings"
            badili_siku = "Change date"
            badili_siku_id = "en_no_of_passengers"

        return {
            "send_reply_button": {
                "type": "button",
                "body": {"text": body_text},
                "action": {
                    "buttons": [
                        {
                            "type": "reply",
                            "reply": {
                                "id": menyu_kuu_id,
                                "title": menyu_kuu,
                            },
                        },
                        {
                            "type": "reply",
                            "reply": {
                                "id": badili_siku_id,
                                "title": badili_siku,
                            },
                        },
                    ]
                },
            }
        }

    async def choose_trip(self, data: Dict[str, Any], cache: Optional[Caches] = None):
        if data.get("lang", "sw") == "sw":
            trip_time_table_train_set_id = data.get("choice_trip", None)
        else:
            trip_time_table_train_set_id = data.get("choice_en_trip", None)
        cached_data = cache.data
        for trip in cached_data:
            if str(trip.get("tripTimeTableTrainSetId")) == trip_time_table_train_set_id:
                cache.update(
                    trip_time_table_train_set_id=trip_time_table_train_set_id,
                    price=trip.get("tripsPrice"),
                    data=trip.get("railwayCars"),
                )
                formmated_response = SGRFormatter.format_response(
                    response=trip.get("railwayCars"),
                    stage="choose_trip",
                    cache=cache,
                    lang=data.get("lang", "sw"),
                )
                return formmated_response
        return {
            "text": "Trip selected successfully but not found in cache",
        }

    async def choose_railway(
        self, data: Dict[str, Any], cache: Optional[Caches] = None
    ):
        if data.get("lang", "sw") == "sw":
            railway_car_id = data.get("choose_railway", None)
        else:
            railway_car_id = data.get("en_choose_railway", None)
        cached_data = cache.data

        for railway_car in cached_data:
            if str(railway_car.get("id")) == railway_car_id:
                cache.update(
                    railway_id=railway_car_id,
                    railway_car_id=railway_car.get("railwayCarId"),
                )
                return await self.request_one_time_password(data, cache=cache)
        return {
            "text": "Railway selected successfully but not found in cache",
        }

    async def request_one_time_password(
        self, data: Dict[str, Any], cache: Optional[Caches] = None
    ):
        one_time_password_params = await sarufi_to_sgr_mapper.map_sarufi_to_sgr(
            data, "request_one_time_password", cache=cache
        )
        response = await sgrapi.request_one_time_password(one_time_password_params)
        response_data = response.get("data")
        if response_data:
            cache.update(
                data=response_data,
                access_key=response_data.get("key"),
            )
            if data.get("lang", "sw") == "sw":
                return {
                    "text": "Tumekutumia nambari ya kuthibitisha (OTP) kupitia SMS. Tafadhali ingiza nambari hiyo ili kuendelea. mfano: 123456",
                }
            return {
                "text": "We have sent you a verification code (OTP) via SMS. Please enter that code to continue. example: 123456",
            }
        return {"text": "One time password request failed", "data": response}

    async def verify_one_time_password(
        self, data: Dict[str, Any], cache: Optional[Caches] = None
    ):
        verify_one_time_password_params = await sarufi_to_sgr_mapper.map_sarufi_to_sgr(
            data, "verify_one_time_password", cache=cache
        )
        response = await sgrapi.verify_one_time_password(
            verify_one_time_password_params
        )
        response_data = response.get("data") if response else None
        if response_data:
            cache.update(
                data=response_data,
                access_token=response.get("data").get("token"),
            )
            return await self.get_available_seats(data, cache=cache)
        return {
            "send_reply_button": {
                "type": "button",
                "body": {
                    "text": "Nambari ya kuthibitisha (OTP) uliyoiingiza si sahihi. Tafadhali jaribu tena.."
                },
                "action": {
                    "buttons": [
                        {
                            "type": "reply",
                            "reply": {
                                "id": "salamu",
                                "title": "Menyu kuu",
                            },
                        }
                    ]
                },
            }
        }

    async def get_available_seats(
        self, data: Dict[str, Any], cache: Optional[Caches] = None
    ):
        get_available_seats_params = await sarufi_to_sgr_mapper.map_sarufi_to_sgr(
            data, "get_available_seats", cache=cache
        )
        response = await sgrapi.get_available_seats(
            get_available_seats_params, token=cache.access_token
        )
        response_data = response.get("data")
        if response_data:
            railway_cars_seats = response_data.get("trainSetRailwayCars")
            for railway_car in railway_cars_seats:
                if railway_car.get("id") == cache.railway_id:
                    cache.update(
                        data=railway_car.get("seats"),
                    )
                    return SGRFormatter.format_response(
                        response=railway_car,
                        stage="get_available_seats",
                        cache=cache,
                        lang=data.get("lang", "sw"),
                    )
            return {
                "text": "Nimeshindwa kupata siti zilizopo kwenye gari ulilochagua, tafadhali jaribu tena.",
            }
        return {
            "text": "Nimeshindwa kupata siti zilizopo kwenye gari ulilochagua, tafadhali jaribu tena.",
        }

    async def get_ticket_price(
        self, data: Dict[str, Any], cache: Optional[Caches] = None
    ):
        ticket_price_params = await sarufi_to_sgr_mapper.map_sarufi_to_sgr(
            data, "get_ticket_price", cache=cache
        )
        response = await sgrapi.get_ticket_price(
            data=ticket_price_params, token=cache.access_token
        )
        response_data = response.get("data")
        if response_data:
            cache.update(
                data=response_data,
                price=response_data.get("price"),
            )
            return {
                "text": "Ticket price fetched successfully",
                "data": response.get("data"),
            }
        return {
            "text": "Nimeshindwa kupata bei ya tiketi, tafadhali jaribu tena baadae."
        }

    async def create_a_booked_seat(
        self, data: Dict[str, Any], cache: Optional[Caches] = None
    ):

        if data.get("lang", "sw") == "sw":
            seat_selection = data.get("choice_otp", "").split(",")
        else:
            seat_selection = data.get("choice_en_otp", "").split(",")
        seat_selection = [seat.strip() for seat in seat_selection if seat.strip()]
        seats_access_key_map = {}
        for selected_seat in seat_selection:
            data.update({"selected_seat": selected_seat})
            booked_seat_params = await sarufi_to_sgr_mapper.map_sarufi_to_sgr(
                data, "create_a_booked_seat", cache=cache
            )

            response = await sgrapi.create_a_booked_seat(
                data=booked_seat_params, token=cache.access_token
            )

            response_data = response.get("data") if response else None
            if response_data:
                seats_access_key_map[booked_seat_params.get("seatId", "")] = (
                    response_data
                )

        if seats_access_key_map:
            cache.update(
                data=seats_access_key_map,
            )
            return await self.create_a_ticket(data, cache=cache)
        print(response)
        if data.get("lang", "sw") == "sw":
            return {
                "text": "Nimeshindwa kukata siti yako, tafadhali jaribu tena baadae.\n\n Hakikisha taarifa zako ulizo weka ni sahihi."
            }
        return {
            "text": "I have failed to book your seat, please try again later.\n\n Make sure the information you entered is correct."
        }

    async def create_a_ticket(
        self, data: Dict[str, Any], cache: Optional[Caches] = None
    ):

        create_ticket_params = await sarufi_to_sgr_mapper.map_sarufi_to_sgr(
            data, "create_a_ticket", cache=cache
        )
        response = await sgrapi.create_a_ticket(
            data=create_ticket_params, token=cache.access_token
        )

        response_data = response.get("data") if response else None
        if response_data:
            cache.update(
                data=response_data,
                passenger_name=create_ticket_params[0]
                .get("departure")
                .get("passengerName"),
                identity_no=create_ticket_params[0].get("departure").get("identityNo"),
                payment_phone_number=create_ticket_params[0]
                .get("departure")
                .get("phone"),
                payer_email=create_ticket_params[0].get("departure").get("email"),
                nationalityIdType=create_ticket_params[0]
                .get("departure")
                .get("nationalityTypeId"),
                ticket_type_id=create_ticket_params[0]
                .get("departure")
                .get("ticketTypeId"),
                price=create_ticket_params[0].get("departure").get("price"),
                payment_identifier=response_data.get("ticketsNo")[0],
                pnr_code=response_data.get("pnr"),
                ticket_no=response_data.get("ticketsNo")[0],
            )
            return SGRFormatter.format_response(
                response=response_data,
                stage="create_a_ticket",
                cache=cache,
                lang=data.get("lang", "sw"),
            )
        print(response)
        if data.get("lang", "sw") == "sw":
            return {
                "text": "Nimeshindwa kuunda tiketi yako, tafadhali jaribu tena baadae.\n\n Hakikisha taarifa zako ulizo weka ni sahihi."
            }
        return {
            "text": "I have failed to create your ticket, please try again later.\n\n Make sure the information you entered is correct."
        }

    async def create_ticket_bill(
        self, data: Dict[str, Any], cache: Optional[Caches] = None
    ):
        create_ticket_bill_params = await sarufi_to_sgr_mapper.map_sarufi_to_sgr(
            data, "create_ticket_bill", cache=cache
        )
        response = await sgrapi.create_a_ticket_bill(
            data=create_ticket_bill_params, token=cache.access_token
        )
        response_data = response.get("data") if response else None
        if response_data:
            print(response_data)
            cache.update(
                data=response_data,
                bill_id=response_data.get("billId"),
                bill_expire_date=response_data.get("expireDate"),
            )
            return await self.get_control_number(data, cache=cache)
        print(response)
        if data.get("lang", "sw") == "sw":
            body_text = "Nimeshindwa kuunda bili ya tiketi yako, tafadhali jaribu tena baadae.\n\n Hakikisha taarifa zako ulizo weka ni sahihi."
            kata_tiketi = "Kata Nyingine"
            kata_tiketi_id = "kata_tiketi"
        else:
            body_text = "I have failed to create your ticket bill, please try again later.\n\n Make sure the information you entered is correct."
            kata_tiketi = "Book Another"
            kata_tiketi_id = "en_kata_tiketi"

        return {
            "send_reply_button": {
                "type": "button",
                "body": {
                    "text": body_text,
                },
                "action": {
                    "buttons": [
                        {
                            "type": "reply",
                            "reply": {
                                "id": kata_tiketi_id,
                                "title": kata_tiketi,
                            },
                        }
                    ]
                },
            }
        }

    async def get_active_payment_providers(
        self, data: Dict[str, Any], cache: Optional[Caches] = None
    ):
        return await sgrapi.get_active_payment_providers(token=cache.access_token)

    async def get_push_payment_providers(
        self, data: Dict[str, Any], cache: Optional[Caches] = None
    ):
        return await sgrapi.get_push_pay_payment_providers(token=cache.access_token)

    async def get_control_number(
        self, data: Dict[str, Any], cache: Optional[Caches] = None
    ):
        print("Getting control NO")
        response = await sgrapi.get_control_no_by_bill_id(
            bill_id=cache.bill_id, token=cache.access_token
        )
        response_data = response.get("data")
        if response_data:
            cache.update(
                data=response_data,
                control_no=response.get("data"),
            )
            if data.get("lang", "sw") == "sw":
                return {
                    "text": "Kumbu kumbu namba yako ya Malipo ni "
                    + response.get("data")
                }
            else:
                return {
                    "text": "Your Payment Control Number is " + response.get("data")
                }
        if data.get("lang", "sw") == "sw":
            return {
                "text": "Nimeshindwa kupata Kumbu kumbu namba yako ya Malipo, tafadhali jaribu tena."
            }
        return {
            "text": "I have failed to get your Payment Control Number, please try again."
        }

    async def initiate_push_payment(
        self, data: Dict[str, Any], cache: Optional[Caches] = None
    ):
        payment_provider = await Utilities.get_mno_provider(cache.payment_phone_number)
        payment_provider_id = sarufi_to_sgr_mapper.MNO_mapper.get(payment_provider)
        print(payment_provider_id)
        response = await sgrapi.initiate_push_to_pay(
            control_no=cache.control_no,
            operator_code=payment_provider_id,
            token=cache.access_token,
        )
        print(response)
        return {"text": "😁"}

    async def get_ticket_details(
        self, data: Dict[str, Any], cache: Optional[Caches] = None
    ):
        if not cache.control_no:
            if data.get("lang", "sw") == "sw":
                body_text = "Nimeshindwa kupata taarifa za tiketi yako, Unaweza pia kuangalia tiketi yako kupitia mfumo wa web kupitia https://sgrticket.trc.co.tz/account/ticket/list\n\n_hakikisha unatumia namba uliyo tumia kununua tiketi."
                kata_tiketi = "Kata Nyingine"
                kata_tiketi_id = "kata_tiketi"
            else:
                body_text = "I have failed to get your ticket information, You can also check your ticket through the web system via https://sgrticket.trc.co.tz/account/ticket/list\n\n_make sure you use the number you used to buy the ticket."
                kata_tiketi = "Book Another"
                kata_tiketi_id = "en_kata_tiketi"
            return {
                "send_reply_button": {
                    "type": "button",
                    "body": {"text": body_text},
                    "action": {
                        "buttons": [
                            {
                                "type": "reply",
                                "reply": {
                                    "id": kata_tiketi_id,
                                    "title": kata_tiketi,
                                },
                            }
                        ]
                    },
                }
            }
        response = await sgrapi.get_ticket_details(token=cache.access_token)
        response_data = response.get("data") if response else None
        if response_data:
            return SGRFormatter.format_response(
                response=response_data, stage="get_ticket_details", cache=cache
            )

        if data.get("lang", "sw") == "sw":
            body_text = "Nimeshindwa kupata taarifa za tiketi yako, Unaweza pia kuangalia tiketi yako kupitia mfumo wa web kupitia https://sgrticket.trc.co.tz/account/ticket/list\n\n_hakikisha unatumia namba uliyo tumia kununua tiketi."
            kata_tiketi = "Kata Nyingine"
            kata_tiketi_id = "kata_tiketi"
        else:
            body_text = "I have failed to get your ticket information, You can also check your ticket through the web system via https://sgrticket.trc.co.tz/account/ticket/list\n\n_make sure you use the number you used to buy the ticket."
            kata_tiketi = "Book Another"
            kata_tiketi_id = "en_kata_tiketi"
        return {
            "send_reply_button": {
                "type": "button",
                "body": {"text": body_text},
                "action": {
                    "buttons": [
                        {
                            "type": "reply",
                            "reply": {
                                "id": kata_tiketi_id,
                                "title": kata_tiketi,
                            },
                        }
                    ]
                },
            }
        }

    async def run(self, stage: str, data: Optional[Dict[str, Any]]):
        print("Running API Gateway")
        print(f"Stage: {stage}")
        print(f"Data: {data}")
        chat_id = data.get("chat_id", None)
        if chat_id:
            if stage == "search_available_trips":
                cache = Caches(chat_id=chat_id).save()
            else:
                cache = Caches.latest_by_chat_id(chat_id)
            if cache:
                func = self.func_mapper.get(stage, None)
                if func:
                    response = await func(data=data, cache=cache)
                    return response
                else:
                    return {"text": "Invalid stage provided"}
