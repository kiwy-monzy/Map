from typing import Optional, Dict, Any
from datetime import datetime, timezone, timedelta
from sqlmodel import Field, SQLModel, create_engine, Session, select, Column, JSON

# Initialize the database
SQLITE_FILENAME = "session_cache.db"
database_url = f"sqlite:///{SQLITE_FILENAME}"
engine = create_engine(database_url, echo=False)

class SessionCache(SQLModel, table=True):
    id: Optional[int] = Field(default=None, primary_key=True)
    phone_number: str = Field(default=None, nullable=True)
    otp_key: Optional[str] = Field(default=None, nullable=True)
    access_token: Optional[str] = Field(default=None, nullable=True)
    current_trip_id: Optional[int] = Field(default=None, nullable=True)
    selected_seats: Optional[Dict[str, Any]] = Field(default={}, sa_column=Column(JSON))
    passenger_name: Optional[str] = Field(default=None, nullable=True)
    passenger_email: Optional[str] = Field(default=None, nullable=True)
    passenger_id: Optional[str] = Field(default=None, nullable=True)
    date_created: datetime = Field(default_factory=lambda: datetime.now(timezone.utc))
    last_updated: datetime = Field(default_factory=lambda: datetime.now(timezone.utc))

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
            if value is not None:
                setattr(self, key, value)
        self.last_updated = datetime.now(timezone.utc)
        return self.save()

    def delete(self):
        with Session(engine) as session:
            session.delete(self)
            session.commit()

    @classmethod
    def get_by_phone(cls, phone: str) -> Optional['SessionCache']:
        with Session(engine) as session:
            return session.exec(
                select(cls)
                .where(cls.phone_number == phone)
                .order_by(cls.date_created.desc())
            ).first()

    @classmethod
    def get_active_session(cls, phone: str, max_age_minutes: int = 30) -> Optional['SessionCache']:
        """Get an active session that's not older than max_age_minutes"""
        with Session(engine) as session:
            cutoff = datetime.now(timezone.utc) - timedelta(minutes=max_age_minutes)
            
            return session.exec(
                select(cls)
                .where(
                    cls.phone_number == phone,
                    cls.date_created >= cutoff
                )
                .order_by(cls.date_created.desc())
            ).first()

def create_db_and_tables():
    SQLModel.metadata.create_all(engine) 