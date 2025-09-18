import pandas as pd
import numpy as np
import torch
import torch.nn as nn
from torch.utils.data import DataLoader, TensorDataset
from sklearn.preprocessing import MinMaxScaler
from sklearn.model_selection import train_test_split
from sklearn.metrics import mean_squared_error
import matplotlib.pyplot as plt


def get_device():
    if torch.cuda.is_available():
        return torch.device("cuda")
    else:
        return torch.device("cpu")


device = get_device()
print("Using device:", device)


def preprocess_data(data):
    # Scale les données sans les targets
    scaler = MinMaxScaler()

    # Preprocessing ici


def preprocess_target_column(data, target_column):
    # Scale les targets (avec un scaler différent)
    scaler = MinMaxScaler()


def create_sequences(data, input_window, output_window, target_column):
    # Crée les séquences d'entrée et de sortie
    input_seq = []
    output_seq = []

    for i in range(len(data) - input_window - output_window + 1):
        input_seq.append(data[i: i + input_window])
        output_seq.append(data[i + input_window: i + input_window + output_window][target_column].values[-1])

    return np.array(input_seq), np.array(output_seq)


def train_model(model, train_loader, val_loader, criterion, optimizer, device, num_epochs=100, patience=10):
    train_loss_history = []
    val_loss_history = []

    best_val_loss = float('inf')
    consecutive_no_improvement = 0

    for epoch in range(num_epochs):
        # Training phase
        model.train()
        train_loss = 0.0
        for inputs, targets in train_loader:
            inputs, targets = inputs.to(device), targets.to(device)
            optimizer.zero_grad()
            outputs = model(inputs)
            targets = targets.reshape(outputs.shape)
            loss = criterion(outputs, targets)
            loss.backward()
            optimizer.step()

            train_loss += loss.item() * inputs.size(0)
        train_loss /= len(train_loader.dataset)
        train_loss_history.append(train_loss)

        # Validation phase
        model.eval()
        val_loss = 0.0
        with torch.no_grad():
            for inputs, targets in val_loader:
                inputs, targets = inputs.to(device), targets.to(device)
                outputs = model(inputs)
                targets = targets.reshape(outputs.shape)
                loss = criterion(outputs, targets)
                val_loss += loss.item() * inputs.size(0)
            val_loss /= len(val_loader.dataset)
            val_loss_history.append(val_loss)

        print(f"Epoch {epoch + 1}/{num_epochs}, Train Loss: {train_loss:.4f}, Val Loss: {val_loss:.4f}")

        # Check for early stopping
        if val_loss < best_val_loss:
            best_val_loss = val_loss
            consecutive_no_improvement = 0
        else:
            consecutive_no_improvement += 1

        if consecutive_no_improvement >= patience:
            print(f"Early stopping at epoch {epoch + 1}. Best validation loss: {best_val_loss:.4f}")
            break

    return train_loss_history, val_loss_history


def predict(model, data, close_scaler, input_window, output_window, target_column, device):
    model.eval()
    data = torch.tensor(data).float().to(device)
    with torch.no_grad():
        prediction = model(data)
    prediction = prediction.cpu().numpy().reshape(-1, 1)
    prediction = close_scaler.inverse_transform(prediction)
    prediction = pd.DataFrame(prediction, columns=[target_column])

    return prediction


# get accuracy for regression
def get_accuracy(y_true, y_pred):
    y_true, y_pred = np.array(y_true), np.array(y_pred)
    return (1 - np.mean(np.abs(y_true - y_pred) / y_true)) * 100


def get_mae(y_true, y_pred):
    y_true, y_pred = np.array(y_true), np.array(y_pred)
    return np.mean(np.abs(y_true - y_pred))


def get_rmse(y_true, y_pred):
    y_true, y_pred = np.array(y_true), np.array(y_pred)
    return np.sqrt(np.mean(np.square(y_true - y_pred)))


def get_mape(y_true, y_pred):
    y_true, y_pred = np.array(y_true), np.array(y_pred)
    return np.mean(np.abs((y_true - y_pred) / y_true)) * 100


def plot_predicted_vs_true_values(y_val, true_values, predicted_values):
    plt.figure(figsize=(14, 8))
    plt.plot(range(len(y_val)), true_values, label="True WinsPb")
    plt.plot(range(len(y_val)), predicted_values, label="Predicted WinsPb")
    plt.xlabel("Seconds")
    plt.ylabel("WinsPb")
    plt.legend()
    plt.title("True vs Predicted WinsPb")
    plt.show()


class LSTMModel(nn.Module):
    # Classe LSTM
    def __init__(self, input_size, hidden_size, num_layers, output_size, dropout_prob=0.7):
        super(LSTMModel, self).__init__()

        self.lstm = nn.LSTM(input_size, hidden_size, num_layers, batch_first=True)
        self.dropout = nn.Dropout(dropout_prob)
        self.fc = nn.Linear(hidden_size, output_size)

    def forward(self, x):
        lstm_out, _ = self.lstm(x)
        dropout_out = self.dropout(lstm_out[:, -1, :])
        output = self.fc(dropout_out)

        return output


def model_training(data):
    data, _ = preprocess_data(data)
    target_column = 'WinsPb'
    data, close_scaler = preprocess_target_column(data, target_column)
    target_column = 'WinsPb'
    input_window = 60
    output_window = 1
    input_data, target_data = create_sequences(data, input_window, output_window, target_column)
    X_train, X_val, y_train, y_val = train_test_split(input_data, target_data, test_size=0.2, random_state=42)
    # Update train and validation dataset to use the GPU
    train_dataset = TensorDataset(torch.tensor(X_train).float().to(device), torch.tensor(y_train).float().to(device))
    val_dataset = TensorDataset(torch.tensor(X_val).float().to(device), torch.tensor(y_val).float().to(device))
    train_loader = DataLoader(train_dataset, batch_size=32, shuffle=True)
    val_loader = DataLoader(val_dataset, batch_size=32, shuffle=False)
    input_size = input_data.shape[2]
    hidden_size = 64
    num_layers = 3
    output_size = output_window
    model = LSTMModel(input_size, hidden_size, num_layers, output_size)
    # Move the model to the GPU
    model = model.to(device)
    criterion = nn.MSELoss()
    optimizer = torch.optim.Adam(model.parameters(), lr=0.005)
    num_epochs = 100
    print("Training the model...")
    train_loss_history, val_loss_history = train_model(model, train_loader, val_loader, criterion, optimizer, device,
                                                       num_epochs)
    last_input_data = X_val[-1]
    predicted_winspb = predict(model, X_val, close_scaler, input_window, output_window, target_column, device)
    true_close_winspb = close_scaler.inverse_transform(y_val.reshape(-1, 1))
    plot_predicted_vs_true_values(y_val, true_close_winspb, predicted_winspb)
    # put the rmse, mae, mape, accuracy in a dataframe
    df = pd.DataFrame({'accuracy': [get_accuracy(true_close_winspb, predicted_winspb)],
                       'rmse': [get_rmse(true_close_winspb, predicted_winspb)],
                       'mae': [get_mae(true_close_winspb, predicted_winspb)],
                       'mape': [get_mape(true_close_winspb, predicted_winspb)], })
    return df


# dataAll = pd.read_csv("data.csv")
dataAll = pd.read_json("data/test_3.json")
model_training(dataAll)