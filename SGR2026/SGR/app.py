import os  # Add this line at the top of your file
from fastapi import FastAPI
from logger import logger
from dotenv import load_dotenv
from medula import APIGateway
from models import create_db_and_tables
from typing import Optional
from fastapi.middleware.cors import CORSMiddleware

app = FastAPI()
app.add_middleware(
    CORSMiddleware, allow_origins=["*"], allow_methods=["*"], allow_headers=["*"]
)

load_dotenv()
logger.info("Loaded environment variables")

# Clear proxy environment variables if they exist
for proxy_var in ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "NO_PROXY"]:
    os.environ.pop(proxy_var, None)

api_gateway = APIGateway()

@app.get("/")
async def index():
    return {"message": "This is the homepage of the API."}

@app.get("/configurations")
async def get_configurations():
    return await api_gateway.run(stage="get_configurations", data=None)

@app.get("/payment-timeout-message")
async def get_payment_timeout_message():
    """
    Returns a JSON response with a payment timeout message and a reply button.
    """
    return {
        "send_reply_button": {
            "type": "button",
            "body": {
                "text": "I'm not able to generate the payment link for you, most likely your booking session timed out.\n\nMake sure to complete booking within the 15-minute window.\n\n_To talk to an agent, click here wa.me/255748373737_",
            },
            "action": {
                "buttons": [
                    {
                        "type": "reply",
                        "reply": {
                            "id": "intro",
                            "title": "Book Now",
                        },
                    }
                ]
            },
        }
    }

@app.post("/search/available/trips")
async def search_available_trips(data: dict, lang: Optional[str] = "sw"):
    data["lang"] = lang
    return await api_gateway.run(stage="search_available_trips", data=data)

@app.post("/choose/trip")
async def choose_trip(data: dict, lang: Optional[str] = "sw"):
    data["lang"] = lang
    return await api_gateway.run(stage="choose_trip", data=data)

@app.post("/choose/railway")
async def choose_railway(data: dict, lang: Optional[str] = "sw"):
    data["lang"] = lang
    return await api_gateway.run(stage="choose_railway", data=data)

@app.post("/request/one/time/password")
async def request_one_time_password(data: dict, lang: Optional[str] = "sw"):
    data["lang"] = lang
    return await api_gateway.run(stage="request_one_time_password", data=data)

@app.post("/verify/one/time/password")
async def verify_one_time_password(data: dict, lang: Optional[str] = "sw"):
    data["lang"] = lang
    return await api_gateway.run(stage="verify_one_time_password", data=data)

@app.post("/get/available/seats")
async def get_available_seats(data: dict, lang: Optional[str] = "sw"):
    data["lang"] = lang
    return await api_gateway.run(stage="get_available_seats", data=data)

@app.post("/get/ticket/price")
async def get_ticket_price(data: dict, lang: Optional[str] = "sw"):
    data["lang"] = lang
    return await api_gateway.run(stage="get_ticket_price", data=data)

@app.post("/create/a/ticket")
async def create_a_ticket(data: dict, lang: Optional[str] = "sw"):
    data["lang"] = lang
    return await api_gateway.run(stage="create_a_booked_seat", data=data)

@app.post("/create/ticket/bill")
async def create_ticket_bill(data: dict, lang: Optional[str] = "sw"):
    data["lang"] = lang
    return await api_gateway.run(stage="create_ticket_bill", data=data)

@app.post("/get/active/payment/providers")
async def get_active_payment_providers(data: dict, lang: Optional[str] = "sw"):
    data["lang"] = lang
    return await api_gateway.run(stage="get_active_payment_providers", data=data)

@app.post("/get/push/payment/providers")
async def get_push_payment_providers(data: dict, lang: Optional[str] = "sw"):
    data["lang"] = lang
    return await api_gateway.run(stage="get_push_payment_providers", data=data)

@app.post("/get/control/number")
async def get_control_number(data: dict, lang: Optional[str] = "sw"):
    data["lang"] = lang
    return await api_gateway.run(stage="get_control_number", data=data)

@app.post("/initiate/push/payment")
async def initiate_push_payment(data: dict, lang: Optional[str] = "sw"):
    data["lang"] = lang
    return await api_gateway.run(stage="initiate_push_payment", data=data)

@app.post("/get/ticket/details")
async def get_ticket_details(data: dict, lang: Optional[str] = "sw"):
    data["lang"] = lang
    return await api_gateway.run(stage="get_ticket_details", data=data)

# Uncomment the following line if you need to initialize the database
# create_db_and_tables()