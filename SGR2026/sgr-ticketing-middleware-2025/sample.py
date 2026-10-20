import os
from fastapi import FastAPI
from logger import logger
from dotenv import load_dotenv
from medula import APIGateway
from models import create_db_and_tables
from typing import Optional
from fastapi.middleware.cors import CORSMiddleware
from flask import Flask, render_template_string
from medula import sarufi_to_sgr_mapper
from fastapi.responses import HTMLResponse

app = FastAPI()
app.add_middleware(
    CORSMiddleware, allow_origins=["*"], allow_methods=["*"], allow_headers=["*"]
)

load_dotenv()
logger.info("Loaded environment variables")
# Clear proxy environment variables if they exist
os.environ.pop("HTTP_PROXY", None)
os.environ.pop("HTTPS_PROXY", None)
os.environ.pop("ALL_PROXY", None)
os.environ.pop("NO_PROXY", None)
api_gateway = APIGateway()

FLOWCHART_TEMPLATE = """
<!DOCTYPE html>
<html>
<head>
    <title>SGR Chatbot Flow</title>
    <script src="https://cdnjs.cloudflare.com/ajax/libs/mermaid/8.11.0/mermaid.min.js"></script>
    <style>
        body { 
            font-family: Arial, sans-serif;
            margin: 20px;
            background: #f5f5f5;
        }
        .mermaid {
            background: white;
            padding: 20px;
            border-radius: 8px;
            box-shadow: 0 2px 4px rgba(0,0,0,0.1);
        }
        h1 {
            color: #333;
            text-align: center;
        }
    </style>
</head>
<body>
    <h1>SGR Chatbot Flow Diagram</h1>
    <div class="mermaid">
        graph TD
            A[Start] --> B{Language Selection}
            B -->|Swahili| C1[Swahili Flow]
            B -->|English| C2[English Flow]
            
            C1 --> D1[Trip Search]
            C2 --> D2[Trip Search]
            
            subgraph Search Process
            D1 --> E1[Select Departure]
            E1 --> F1[Select Destination]
            F1 --> G1[Choose Travel Date]
            G1 --> H1[Number of Passengers]
            
            D2 --> E2[Select Departure]
            E2 --> F2[Select Destination]
            F2 --> G2[Choose Travel Date]
            G2 --> H2[Number of Passengers]
            end
            
            H1 & H2 --> I[Search Available Trips]
            
            I --> J{Available Trains?}
            J -->|Yes| K[Show Train Options]
            J -->|No| L[Show Error & Options]
            
            K --> M[Select Train]
            M --> N[Show Available Carriages]
            N --> O[Select Carriage]
            
            O --> P[Phone Number Entry]
            P --> Q[Request OTP]
            Q --> R[OTP Verification]
            
            R --> S{OTP Valid?}
            S -->|Yes| T[Show Seat Map]
            S -->|No| Q
            
            T --> U[Seat Selection]
            U --> V[Enter Passenger Details]
            
            V --> W[Show Price]
            W --> X[Payment Process]
            
            X --> Y{Payment Success?}
            Y -->|Yes| Z[Show Ticket Details]
            Y -->|No| AA[Show Payment Error]
            
            Z --> AB[End]
            L --> AC[Main Menu/Try Again]
            AA --> AD[Retry Payment]
            
            style A fill:#d4e6f1
            style B fill:#d5f5e3
            style Z fill:#fadbd8
            style AB fill:#fadbd8
    </div>
    <script>
        mermaid.initialize({
            startOnLoad: true,
            theme: 'default',
            flowchart: {
                useMaxWidth: true,
                htmlLabels: true,
                curve: 'basis'
            }
        });
    </script>
</body>
</html>
"""

@app.get("/flow", response_class=HTMLResponse)
async def show_flow():
    """Display the chatbot flow diagram"""
    return FLOWCHART_TEMPLATE


@app.get("/")
async def index():
    return {"message": "This is the homepage of the API."}


@app.get("/configurations")
async def get_configurations():
    return await api_gateway.run(stage="get_configurations", data=None)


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


# create_db_and_tables()
