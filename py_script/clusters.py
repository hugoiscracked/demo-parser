from sklearn.decomposition import PCA
import pandas as pd
import numpy as np
import matplotlib.pyplot as plt
import json

from sklearn.cluster import DBSCAN
from sklearn.preprocessing import StandardScaler, MinMaxScaler


def blacklist(key):
    banned = ['Round']
    if key in banned:
        return False
    return True


def redTeam(key):
    if "Player" in key or "Blue" in key:
        return False
    return blacklist(key)


def blueTeam(key):
    if "Player" in key or "Red" in key:
        return False
    return blacklist(key)


def playersInfo(key):
    if "Team" in key or "health" in key:
        return False
    return blacklist(key)


def halfPlayer1(key):
    banned = ["Player6_", "Player7_", "Player8_", "Player9_", "Player10_", "Player11_"]
    for ban in banned:
        if ban in key:
            return False
    if key in banned or "Team" in key:
        return False
    return blacklist(key)


def halfPlayer2(key):
    banned = ["Player0_", "Player1_", "Player2_", "Player3_", "Player4_", "Player5_"]
    for ban in banned:
        if ban in key:
            return False
    if key in banned or "Team" in key:
        return False
    return blacklist(key)


def TeamHealth1(key):
    banned = ["Player6_", "Player7_", "Player8_", "Player9_", "Player10_", "Player11_", "_x", "_y", "_z", "Pos",
              "Angle"]
    for ban in banned:
        if ban in key:
            return False
    if key in banned or "Blue" in key:
        return False
    return blacklist(key)


def TeamHealth2(key):
    banned = ["Player0_", "Player1_", "Player2_", "Player3_", "Player4_", "Player5_", "_x", "_y", "_z", "Pos", "Angle"]
    for ban in banned:
        if ban in key:
            return False
    if key in banned or "Red" in key:
        return False
    return blacklist(key)


def AverageHealth(key):
    banned = ["_x", "_y", "_z", "Pos", "Angle"]
    for ban in banned:
        if ban in key:
            return False
    if key in banned:
        return False
    return blacklist(key)


def getPlayerPosKey(keys):
    temp_key = ""
    index = 0
    keys_tab = []
    for key in keys:
        if ("_x" in key or "_y" in key) and "Player" in key:
            if (index - 1) % 2 == 0 and index != 0:
                keys_tab.append([temp_key, key])
            index += 1
            temp_key = key
    return keys_tab


def getPlayerHealthKey(keys):
    tick_key = 'Tick'
    index = 0
    keys_tab = []
    for key in keys:
        if "_health" in key and "Player" in key:
            keys_tab.append([tick_key, key])
    return keys_tab


def makeCluster(dataset, eps):
    scaler = MinMaxScaler(feature_range=(0, 1))
    clt = DBSCAN(eps=eps, min_samples=5).fit(dataset)
    # print("cluster done : " + str(dataset.shape) + "; " + str(max(clt.labels_)))
    return clt.labels_


def formatCluster(name, labeling):
    cluster_format = {name: {}}
    key = 0
    for val in labeling:
        cluster_format[name][str(key)] = int(val)
        key += 1
    return (labeling, cluster_format)


def show(raw_data, labeling, keys, name):
    fig = plt.figure(figsize=(10, 10))
    ax = fig.add_subplot(111)
    # ax.imshow(plt.imread("process.png"), extent=[-5600, 5600, -4200, 4200])

    for key in keys:
        ax.scatter(raw_data.get(key=key[0]), raw_data.get(key=key[1]), c=labeling, s=1)

    ax.set_xlabel(keys[0][0])
    ax.set_ylabel(keys[0][1])

    ax.set_title("DBSCAN Clustering : " + str(max(labeling)) + " clusters     " + name)
    # plt.colorbar(scatter)
    plt.show()


def compile(data, name, eps):
    data_lab = makeCluster(data, eps)
    return formatCluster(name, data_lab)


# ----- Main -------

def main(filename):
    filename = './parsed_demos/' + filename
    pd.set_option('display.max_columns', 85)
    raw_data = pd.read_json(filename)

    dataAll_ = []
    red_team_ = []
    blue_team_ = []
    players_ = []
    half_player1_ = []
    half_player2_ = []
    teamHealth1_ = []
    teamHealth2_ = []
    averageHealth_ = []

    dataAll_keys = []
    red_team_keys = []
    blue_team_keys = []
    players_keys = []
    half_player1_keys = []
    half_player2_keys = []
    teamHealth1_keys = []
    teamHealth2_keys = []
    averageHealth_keys = []

    for key in raw_data.keys():
        if blacklist(key):
            dataAll_.append(raw_data.get(key=key))
            dataAll_keys.append(key)

        if redTeam(key):
            red_team_.append(raw_data.get(key=key))
            red_team_keys.append(key)

        if blueTeam(key):
            blue_team_.append(raw_data.get(key=key))
            blue_team_keys.append(key)

        if playersInfo(key):
            players_.append(raw_data.get(key=key))
            players_keys.append(key)

        if halfPlayer1(key):
            half_player1_.append(raw_data.get(key=key))
            half_player1_keys.append(key)

        if halfPlayer2(key):
            half_player2_.append(raw_data.get(key=key))
            half_player2_keys.append(key)

        if TeamHealth1(key):
            teamHealth1_.append(raw_data.get(key=key))
            teamHealth1_keys.append(key)

        if TeamHealth2(key):
            teamHealth2_.append(raw_data.get(key=key))
            teamHealth2_keys.append(key)

        if AverageHealth(key):
            averageHealth_.append(raw_data.get(key=key))
            averageHealth_keys.append(key)

    dataAll = np.array(list(zip(*dataAll_)))
    red_team = np.array(list(zip(*red_team_)))
    blue_team = np.array(list(zip(*blue_team_)))
    players = np.array(list(zip(*players_)))
    half_player1 = np.array(list(zip(*half_player1_)))
    half_player2 = np.array(list(zip(*half_player2_)))
    teamHealth1 = np.array(list(zip(*teamHealth1_)))
    teamHealth2 = np.array(list(zip(*teamHealth2_)))
    averageHealth = np.array(list(zip(*averageHealth_)))

    clusters = []
    let_show = False

    # all data
    labeling, cluster = compile(dataAll, "dataAll", 2500)
    clusters.append(cluster)
    if let_show:
        show(raw_data, labeling,
             [['TeamBlueAveragePosX', 'TeamBlueAveragePosY'], ['TeamRedAveragePosX', 'TeamRedAveragePosY']], "dataAll")

    # red team
    labeling, cluster = compile(red_team, "redTeam", 200)
    clusters.append(cluster)
    if let_show:
        show(raw_data, labeling, [['TeamRedAveragePosX', 'TeamRedAveragePosY']], "redTeam")

    # red team
    labeling, cluster = compile(blue_team, "blueTeam", 200)
    clusters.append(cluster)
    if let_show:
        show(raw_data, labeling, [['TeamBlueAveragePosX', 'TeamBlueAveragePosY']], "blueTeam")

    # Players
    labeling, cluster = compile(players, "Players", 2300)
    clusters.append(cluster)
    if let_show:
        show(raw_data, labeling, getPlayerPosKey(players_keys), "Players")

    # halfPlayer1
    labeling, cluster = compile(half_player1, "halfPlayer1", 1300)
    clusters.append(cluster)
    if let_show:
        show(raw_data, labeling, getPlayerPosKey(half_player1_keys), "halfPlayer1")

    # halfPlayer2
    labeling, cluster = compile(half_player2, "halfPlayer2", 1300)
    clusters.append(cluster)
    if let_show:
        show(raw_data, labeling, getPlayerPosKey(half_player2_keys), "halfPlayer2")

    # teamHealth1
    # getPlayerPosKey(teamHealth1_keys)
    # getPlayerHealthKey(teamHealth1_keys)
    labeling, cluster = compile(teamHealth1, "teamHealth1", 150)
    clusters.append(cluster)
    if let_show:
        show(raw_data, labeling, [['Tick', 'TeamBlueHealth']], "teamHealth1")

    # teamHealth2
    labeling, cluster = compile(teamHealth2, "teamHealth2", 150)
    clusters.append(cluster)
    if let_show:
         show(raw_data, labeling, [['Tick', 'TeamRedHealth']], "teamHealth2")

    # AverageHealth
    labeling, cluster = compile(averageHealth, "AverageHealth", 150)
    clusters.append(cluster)
    if let_show:
        show(raw_data, labeling, [['Tick', 'TeamRedHealth'], ['Tick', 'TeamBlueHealth']], "AverageHealth")

    return (len(raw_data['Tick']), clusters)
