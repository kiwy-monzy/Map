from typing import Optional, Dict, Any
from dotenv import load_dotenv
from datetime import datetime, timezone
from sqlmodel.sql.expression import Select, SelectOfScalar
from sqlmodel import Field, SQLModel, create_engine, Session, select, Column, JSON


# INITIALIZE THE DATABASE
SQLITE_FILENAME = "database.db"
database_url = f"sqlite:///{SQLITE_FILENAME}"
engine = create_engine(database_url, echo=False)

# Configure database caching
SelectOfScalar.inherit_cache = True  # type: ignore
Select.inherit_cache = True  # type: ignore

# Load environment variables
load_dotenv()


class Caches(SQLModel, table=True):
    id: Optional[int] = Field(default=None, primary_key=True)
    chat_id: str = Field(default=None, nullable=True)
    access_key: Optional[str] = Field(default=None, nullable=True)
    access_token: Optional[str] = Field(default=None, nullable=True)
    payment_phone_number: Optional[str] = Field(default=None, nullable=True)
    payment_provider: Optional[str] = Field(default=None, nullable=True)
    payment_provider_id: Optional[str] = Field(default=None, nullable=True)
    payer_email: Optional[str] = Field(default=None, nullable=True)
    boarding_station_id: Optional[int] = Field(default=None, nullable=True)
    landing_station_id: Optional[int] = Field(default=None, nullable=True)
    railway_id : Optional[int] = Field(default=None, nullable=True)
    railway_car_id: Optional[str] = Field(default=None, nullable=True)
    trip_time_table_train_set_id: Optional[int] = Field(default=None, nullable=True)
    data: Optional[Dict[str, Any]] = Field(
        default={}, sa_column=Column(JSON)
    )
    nationalityIdType: Optional[str] = Field(default=19, nullable=True)
    identity_no:Optional[int]  = Field(default=None, nullable=True)
    passenger_name: Optional[str] = Field(default=None, nullable=True)
    booking_type: Optional[int] = Field(default=0, nullable=True)
    ticket_type_id: Optional[int] = Field(default=None, nullable=True)
    price : Optional[int] = Field(default=None, nullable=True)
    payment_identifier: Optional[str] = Field(default=None, nullable=True)
    group_reference: Optional[str] = Field(default=None, nullable=True)
    control_no: Optional[str] = Field(default=None, nullable=True)
    boarding_station_name: Optional[str] = Field(default=None, nullable=True)
    landing_station_name: Optional[str] = Field(default=None, nullable=True)
    departure_date: Optional[str] = Field(default=None, nullable=True)
    return_date: Optional[str] = Field(default=None, nullable=True)
    passenger_count: Optional[int] = Field(default=1, nullable=True)
    oneway: Optional[bool] = Field(default=True, nullable=True)
    login_type : Optional[int] = Field(default=2, nullable=True)
    is_reservation: Optional[bool] = Field(default=False, nullable=True)
    direction_type: Optional[int] = Field(default=0, nullable=True)
    pnr_code: Optional[str] = Field(default=None, nullable=True)
    ticket_no: Optional[str] = Field(default=None, nullable=True)
    bill_id: Optional[str] = Field(default=None, nullable=True)
    bill_expire_date: Optional[str] = Field(default=None, nullable=True)
    route_id: Optional[int] = Field(default=None, nullable=True)
    seat_id: Optional[int] = Field(default=None, nullable=True)
    date_created: Optional[datetime] = Field(default_factory=lambda: datetime.now(timezone.utc), nullable=True)
    updated_at: Optional[datetime] = Field(default_factory=lambda: datetime.now(timezone.utc), nullable=True)

    # Needed for Column(JSON)
    class Config:
        arbitrary_types_allowed = True

    def save(self):
        with Session(engine) as session:
            session.add(self)
            session.commit()
            session.refresh(self)
        return self

    def update(self, **kwargs):
        for key, value in kwargs.items():
            if value:
                setattr(self, key, value)
        self.updated_at = datetime.now(timezone.utc)
        return self.save()

    def delete(self):
        with Session(engine) as session:
            session.delete(self)
            session.commit()

    @classmethod
    def by_id(cls, id: int):
        with Session(engine) as session:
            return session.get(cls, id)

    @classmethod
    def latest_by_chat_id(cls, chat_id: str):
        with Session(engine) as session:
            return session.exec(select(cls).where(cls.chat_id == chat_id).order_by(cls.date_created.desc())).first()


def create_db_and_tables():
    SQLModel.metadata.create_all(engine)
