import torch
from transformers import AutoTokenizer, AutoModelForCausalLM, BitsAndBytesConfig
from pathlib import Path
import os
import json
from tqdm import tqdm
import requests
import logging
from datetime import datetime
import yaml

class DeepSeekAI:
    def __init__(self, config_path="config.yaml"):
        """
        Initialize the DeepSeek AI model with configuration
        Args:
            config_path (str): Path to configuration file
        """
        # Load configuration
        self.config = self._load_config(config_path)
        
        # Setup logging
        self._setup_logging()
        
        # Setup device
        self.device = "cuda" if torch.cuda.is_available() and self.config['use_gpu'] else "cpu"
        self.logger.info(f"Using device: {self.device}")
        
        # Initialize paths
        self.model_dir = Path(self.config['model_dir']) / self.config['model_name'].split("/")[-1]
        self.cache_dir = Path(self.config['cache_dir'])
        
        # Create necessary directories
        self.model_dir.mkdir(parents=True, exist_ok=True)
        self.cache_dir.mkdir(parents=True, exist_ok=True)
        
        # Initialize conversation history
        self.conversation_history = []
        self.load_conversation_history()
        
        # Setup model
        self._setup_model()

    def _load_config(self, config_path):
        """Load configuration from YAML file"""
        default_config = {
            'model_name': "deepseek-ai/deepseek-coder-1.3b-base",
            'model_dir': "models",
            'cache_dir': "cache",
            'use_gpu': True,
            'use_quantization': True,
            'max_history': 10,
            'generation': {
                'max_length': 512,
                'temperature': 0.7,
                'top_p': 0.9,
                'top_k': 50,
                'repetition_penalty': 1.1
            },
            'logging': {
                'level': 'INFO',
                'file': 'deepseek_ai.log'
            }
        }

        try:
            with open(config_path, 'r') as f:
                config = yaml.safe_load(f)
                return {**default_config, **(config or {})}
        except FileNotFoundError:
            print(f"Config file not found at {config_path}, using default configuration")
            return default_config

    def _setup_logging(self):
        """Setup logging configuration"""
        self.logger = logging.getLogger('DeepSeekAI')
        self.logger.setLevel(self.config['logging']['level'])
        
        formatter = logging.Formatter('%(asctime)s - %(name)s - %(levelname)s - %(message)s')
        
        # File handler
        fh = logging.FileHandler(self.config['logging']['file'])
        fh.setFormatter(formatter)
        self.logger.addHandler(fh)
        
        # Console handler
        ch = logging.StreamHandler()
        ch.setFormatter(formatter)
        self.logger.addHandler(ch)

    def _download_with_progress(self, url, dest):
        """Download file with progress bar"""
        response = requests.get(url, stream=True)
        total_size = int(response.headers.get('content-length', 0))
        
        with open(dest, 'wb') as f, tqdm(
            desc=dest.name,
            total=total_size,
            unit='iB',
            unit_scale=True,
            unit_divisor=1024,
        ) as pbar:
            for data in response.iter_content(chunk_size=1024):
                size = f.write(data)
                pbar.update(size)

    def _setup_model(self):
        """Set up the model with quantization if enabled"""
        self.logger.info("Setting up model...")
        
        try:
            # Setup quantization config if enabled
            quantization_config = None
            if self.config['use_quantization'] and self.device == "cuda":
                self.logger.info("Setting up quantization...")
                quantization_config = BitsAndBytesConfig(
                    load_in_4bit=True,
                    bnb_4bit_compute_dtype=torch.float16
                )

            # Load tokenizer
            self.logger.info("Loading tokenizer...")
            self.tokenizer = AutoTokenizer.from_pretrained(
                self.config['model_name'],
                cache_dir=self.cache_dir,
                local_files_only=False
            )

            # Load model with modified settings
            self.logger.info("Loading model...")
            model_kwargs = {
                'cache_dir': self.cache_dir,
                'torch_dtype': torch.float16 if self.device == "cuda" else torch.float32,
            }
            
            if quantization_config:
                model_kwargs['quantization_config'] = quantization_config
                model_kwargs['device_map'] = "auto"
            
            self.model = AutoModelForCausalLM.from_pretrained(
                self.config['model_name'],
                **model_kwargs
            )

            if not quantization_config:
                self.model = self.model.to(self.device)

            self.logger.info("Model setup completed successfully!")
            
        except Exception as e:
            self.logger.error(f"Error setting up model: {str(e)}")
            raise

    def load_conversation_history(self):
        """Load conversation history from file"""
        history_file = self.cache_dir / "conversation_history.json"
        if history_file.exists():
            try:
                with open(history_file, 'r') as f:
                    self.conversation_history = json.load(f)
            except Exception as e:
                self.logger.error(f"Error loading conversation history: {str(e)}")

    def save_conversation_history(self):
        """Save conversation history to file"""
        history_file = self.cache_dir / "conversation_history.json"
        try:
            with open(history_file, 'w') as f:
                json.dump(self.conversation_history, f)
        except Exception as e:
            self.logger.error(f"Error saving conversation history: {str(e)}")

    def generate_response(self, prompt, **kwargs):
        """
        Generate a response for the given prompt
        Args:
            prompt (str): Input prompt
            **kwargs: Override default generation parameters
        Returns:
            str: Generated response
        """
        try:
            # Add prompt to history
            self.conversation_history.append({
                "role": "user",
                "content": prompt,
                "timestamp": datetime.now().isoformat()
            })
            
            # Create full context from history
            full_context = "\n".join([
                f"{'AI' if msg['role'] == 'assistant' else 'User'}: {msg['content']}"
                for msg in self.conversation_history[-self.config['max_history']:]
            ])
            
            # Prepare generation parameters
            gen_params = {**self.config['generation'], **kwargs}
            
            # Encode the prompt
            inputs = self.tokenizer(
                full_context, 
                return_tensors="pt", 
                padding=True, 
                truncation=True
            ).to(self.device)
            
            # Generate response with attention mask
            with torch.no_grad():
                outputs = self.model.generate(
                    inputs.input_ids,
                    attention_mask=inputs.attention_mask,  # Add attention mask here
                    max_length=gen_params['max_length'],
                    temperature=gen_params['temperature'],
                    top_p=gen_params['top_p'],
                    top_k=gen_params['top_k'],
                    repetition_penalty=gen_params['repetition_penalty'],
                    do_sample=True,
                    pad_token_id=self.tokenizer.eos_token_id
                )
            
            # Decode response
            response = self.tokenizer.decode(outputs[0], skip_special_tokens=True)
            response = response[len(full_context):].strip()
            
            # Add response to history
            self.conversation_history.append({
                "role": "assistant",
                "content": response,
                "timestamp": datetime.now().isoformat()
            })
            
            # Save updated history
            self.save_conversation_history()
            
            return response
            
        except Exception as e:
            self.logger.error(f"Error generating response: {str(e)}")
            return "Sorry, I encountered an error generating a response."

    def clear_history(self):
        """Clear conversation history"""
        self.conversation_history = []
        self.save_conversation_history()

def check_system_requirements():
    """Check if system meets requirements"""
    requirements = {
        'disk_space': 3,  # GB
        'ram': 8,  # GB
        'cuda': True if torch.cuda.is_available() else False
    }
    
    # Check disk space
    if os.name == 'posix':
        st = os.statvfs('.')
        free_space_gb = (st.f_bavail * st.f_frsize) / (1024**3)
    else:
        import ctypes
        free_bytes = ctypes.c_ulonglong(0)
        ctypes.windll.kernel32.GetDiskFreeSpaceExW(ctypes.c_wchar_p('.'), None, None, ctypes.pointer(free_bytes))
        free_space_gb = free_bytes.value / (1024**3)
    
    # Check RAM
    import psutil
    ram_gb = psutil.virtual_memory().total / (1024**3)
    
    return {
        'disk_space_ok': free_space_gb > requirements['disk_space'],
        'ram_ok': ram_gb > requirements['ram'],
        'cuda_available': requirements['cuda'],
        'free_space_gb': free_space_gb,
        'ram_gb': ram_gb
    }

def main():
    """Main function to run the DeepSeek AI chatbot"""
    try:
        # Check system requirements
        sys_check = check_system_requirements()
        if not sys_check['disk_space_ok']:
            print(f"Warning: Low disk space. Available: {sys_check['free_space_gb']:.1f}GB")
            if not input("Continue anyway? (y/n): ").lower().startswith('y'):
                return
        
        # Initialize AI
        ai = DeepSeekAI()
        
        print("\nDeepSeek AI Chatbot")
        print("Commands: 'quit' to exit, 'clear' to clear history")
        print("-" * 50)
        
        while True:
            # Get user input
            user_input = input("\nYou: ").strip()
            
            if user_input.lower() == 'quit':
                print("Goodbye!")
                break
            elif user_input.lower() == 'clear':
                ai.clear_history()
                print("Conversation history cleared!")
                continue
            
            # Generate and print response
            print("\nAI:", end=" ")
            response = ai.generate_response(user_input)
            print(response)

    except KeyboardInterrupt:
        print("\nExiting...")
    except Exception as e:
        print(f"\nAn error occurred: {str(e)}")

if __name__ == "__main__":
    main()
